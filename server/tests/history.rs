//! The long history of the devices: the detail is summed up per hour and per local day, curves over
//! long periods read the summaries, and the detail is deleted only once summed up.

use breezone_server::db;
use breezone_server::rollup::{self, Level};
use chrono::TimeZone;
use chrono_tz::Europe::Paris;

async fn database() -> db::Db {
    let dir = std::env::temp_dir().join(format!("breezone-history-{}-{}", std::process::id(), rand_suffix()));
    let _ = std::fs::remove_dir_all(&dir);
    db::connect(&dir.join("breezone.db")).await.unwrap()
}

/// Unique within the run: the clock alone is too coarse for two tests started together (macOS).
fn rand_suffix() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}-{n}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())
}

fn at(day: u32, hour: u32, minute: u32) -> i64 {
    Paris.with_ymd_and_hms(2026, 3, day, hour, minute, 0).unwrap().timestamp()
}

#[tokio::test]
async fn hours_and_days_are_summed_up_and_read_by_period() {
    let db = database().await;
    let source = db::insert_source(&db, "shelly", "Compteur", "{}").await.unwrap();
    db::ensure_source_device(&db, source, "shelly", "em1:0", "energy.power", "Compteur").await.unwrap();
    let device: i64 = sqlx::query_scalar("SELECT id FROM devices").fetch_one(&db).await.unwrap();
    // Two days (the clocks change on the night of the 29th of March), a point every 5 minutes:
    // the power is the hour of the day × 100 W; the counter grows by 1 kWh per hour.
    let mut samples = vec![];
    for day in [28u32, 29] {
        for hour in 0..24u32 {
            for minute in (0..60).step_by(5) {
                let Some(t) = Paris.with_ymd_and_hms(2026, 3, day, hour, minute, 0).single() else { continue };
                let ts = t.timestamp();
                samples.push(db::DeviceSample { device_id: device, ts, field: "power".into(), value: hour as f64 * 100.0 });
                samples.push(db::DeviceSample { device_id: device, ts, field: "energy_in".into(), value: ((ts - at(28, 0, 0)) / 3600) as f64 });
            }
        }
    }
    db::insert_device_samples(&db, &samples).await.unwrap();

    rollup::roll_up(&db, Paris, at(30, 10, 0)).await.unwrap();
    let hour: f64 =
        sqlx::query_scalar("SELECT value FROM device_hourly WHERE device_id = ? AND field = 'power' AND ts = ?").bind(device).bind(at(28, 14, 0)).fetch_one(&db).await.unwrap();
    assert_eq!(hour, 1400.0, "the mean of the hour");
    let days: Vec<(i64, f64)> = sqlx::query_as("SELECT ts, value FROM device_daily WHERE device_id = ? AND field = 'power' ORDER BY ts").bind(device).fetch_all(&db).await.unwrap();
    assert_eq!(days.iter().map(|d| d.0).collect::<Vec<_>>(), vec![at(28, 0, 0), at(29, 0, 0)], "a point at each local midnight");
    assert_eq!(days[0].1, 1150.0, "the mean of 0 to 2300 W");
    let counter: f64 =
        sqlx::query_scalar("SELECT value FROM device_daily WHERE device_id = ? AND field = 'energy_in' AND ts = ?").bind(device).bind(at(28, 0, 0)).fetch_one(&db).await.unwrap();
    assert_eq!(counter, 23.0, "a counter keeps its last value of the day");

    // A curve over days reads the daily summary, one over hours the hourly one.
    let daily = rollup::device_points(&db, Paris, device, at(28, 0, 0), at(30, 0, 0), Level::Daily).await.unwrap();
    assert_eq!(daily.iter().filter(|p| p.field == "power").count(), 2);
    let hourly = rollup::device_points(&db, Paris, device, at(28, 0, 0), at(29, 0, 0), Level::Hourly).await.unwrap();
    assert_eq!(hourly.iter().filter(|p| p.field == "power").count(), 24);
    assert_eq!(rollup::device_oldest(&db, device).await.unwrap(), Some(at(28, 0, 0)));

    // Run again: nothing summed twice, nothing missed.
    rollup::roll_up(&db, Paris, at(30, 10, 0)).await.unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM device_hourly WHERE field = 'power'").fetch_one(&db).await.unwrap();
    assert_eq!(n, 47, "47 hours: the 29th of March has 23");

    // The detail goes after its retention, the summaries stay.
    rollup::purge(&db, Paris, 1, 30).await.unwrap();
    let detail: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM device_samples").fetch_one(&db).await.unwrap();
    assert_eq!(detail, 0, "summed up and older than a day: deleted, in batches");
    let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM device_daily").fetch_one(&db).await.unwrap();
    assert_eq!(kept, 4);
}

#[tokio::test]
async fn the_days_of_a_zone_are_kept_once_its_readings_go() {
    let db = database().await;
    let inst = db::insert_installation(&db, "Maison", "127.0.0.1", 3000, true).await.unwrap();
    // The 28th of March: on until noon at 19 °C for a setpoint of 20 °C, then off at 17 °C.
    for hour in 0..24u32 {
        for minute in (0..60).step_by(5) {
            let on = hour < 12;
            sqlx::query("INSERT INTO readings (installation_id, system_id, zone_id, ts, room_temp, humidity, setpoint, is_on, mode) VALUES (?, 1, 2, ?, ?, 50, 20.0, ?, 3)")
                .bind(inst.id)
                .bind(at(28, hour, minute))
                .bind(if on { 19.0 } else { 17.0 })
                .bind(on)
                .execute(&db)
                .await
                .unwrap();
        }
    }
    rollup::roll_up(&db, Paris, at(30, 10, 0)).await.unwrap();
    let days = rollup::zone_days(&db, inst.id, 1, 2, at(27, 0, 0)).await.unwrap();
    assert_eq!(days.len(), 1);
    let d = &days[0];
    assert_eq!((d.ts, d.room_temp, d.humidity, d.setpoint), (at(28, 0, 0), Some(18.0), Some(50), Some(20.0)));
    assert_eq!(d.is_on, Some(true), "on half of the day");
    assert_eq!(rollup::zone_oldest(&db, inst.id, 1, 2).await.unwrap(), Some(at(28, 0, 0)));

    rollup::purge(&db, Paris, 1, 30).await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM readings").fetch_one(&db).await.unwrap();
    assert_eq!(left, 0, "the readings went, their day stays");
    assert_eq!(rollup::zone_days(&db, inst.id, 1, 2, 0).await.unwrap().len(), 1);
}

#[tokio::test]
async fn the_retention_set_from_the_web_wins_over_the_environment() {
    use breezone_server::retention::{self, Retention};
    let db = database().await;
    let cfg = breezone_server::config::Config::for_tests(std::env::temp_dir());
    let env = Retention { history_days: cfg.history_retention_days, events_days: cfg.events_retention_days };
    assert_eq!(retention::get(&db, &cfg).await.unwrap(), env, "nothing set: the environment");

    retention::set(&db, &cfg, Retention { history_days: 365, events_days: env.events_days }).await.unwrap();
    assert_eq!(retention::get(&db, &cfg).await.unwrap(), Retention { history_days: 365, events_days: env.events_days });
    assert_eq!(db::get_setting(&db, retention::EVENTS_SETTING).await.unwrap(), None, "the value of the environment is not stored");

    retention::set(&db, &cfg, env).await.unwrap();
    assert_eq!(db::get_setting(&db, retention::HISTORY_SETTING).await.unwrap(), None, "back to the environment");
}

#[tokio::test]
async fn a_longer_retention_does_not_forget_what_was_deleted() {
    let db = database().await;
    let source = db::insert_source(&db, "shelly", "Compteur", "{}").await.unwrap();
    db::ensure_source_device(&db, source, "shelly", "em1:0", "energy.power", "Compteur").await.unwrap();
    let device: i64 = sqlx::query_scalar("SELECT id FROM devices").fetch_one(&db).await.unwrap();
    let now = db::now();
    let samples: Vec<_> = (0..40).map(|d| db::DeviceSample { device_id: device, ts: now - d * 86_400, field: "power".into(), value: 100.0 }).collect();
    db::insert_device_samples(&db, &samples).await.unwrap();

    rollup::purge(&db, Paris, 10, 30).await.unwrap();
    let from = rollup::detail_from(&db).await.unwrap().expect("set by the purge");
    assert!((now - 10 * 86_400 - from).abs() < 2 * 86_400, "about 10 days ago");
    // The administrator now keeps 90 days: the detail deleted before stays missing.
    rollup::purge(&db, Paris, 90, 30).await.unwrap();
    assert_eq!(rollup::detail_from(&db).await.unwrap(), Some(from));
}

#[tokio::test]
async fn a_removed_source_takes_its_blocks_off_the_pages() {
    let db = database().await;
    let home = db::insert_installation(&db, "Maison", "127.0.0.1", 1, false).await.unwrap().id;
    let tv = db::insert_source(&db, "samsungtv", "Salon", "{}").await.unwrap();
    let plug = db::insert_source(&db, "shelly", "Prise", "{}").await.unwrap();
    db::ensure_source_device(&db, tv, "samsungtv", "tv", "media.tv").await.unwrap();
    db::ensure_source_device(&db, plug, "shelly", "switch:0", "switch").await.unwrap();
    let id = |source: i64| {
        let db = db.clone();
        async move { sqlx::query_scalar::<_, i64>("SELECT id FROM devices WHERE source_id = ?").bind(source).fetch_one(&db).await.unwrap() }
    };
    let (tv_device, plug_device) = (id(tv).await, id(plug).await);
    let layout = serde_json::json!({"version": 1, "blocks": [
        {"id": "a", "type": "device", "size": "quarter", "config": {"device_id": tv_device}},
        {"id": "b", "type": "chart", "size": "half", "config": {"device_id": plug_device, "curves": ["power"]}},
        {"id": "c", "type": "weather", "size": "full", "config": {}}
    ]});
    db::set_dashboard(&db, home, "overview", None, &layout.to_string()).await.unwrap();
    db::set_dashboard(&db, home, "mobile", None, &layout.to_string()).await.unwrap();

    assert!(db::delete_source(&db, tv).await.unwrap());
    for page in ["overview", "mobile"] {
        let left: serde_json::Value = serde_json::from_str(&db::dashboard(&db, home, page, None).await.unwrap().unwrap()).unwrap();
        let ids: Vec<&str> = left["blocks"].as_array().unwrap().iter().map(|b| b["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["b", "c"], "{page}: the TV's block is gone, the others stay");
    }
    // A device gone from its source goes from the pages too.
    db::delete_source_devices(&db, plug, &["switch:0".to_string()]).await.unwrap();
    let left: serde_json::Value = serde_json::from_str(&db::dashboard(&db, home, "overview", None).await.unwrap().unwrap()).unwrap();
    assert_eq!(left["blocks"].as_array().unwrap().len(), 1);
}
