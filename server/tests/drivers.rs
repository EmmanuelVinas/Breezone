//! Drivers (ADR 0013): a source of devices is configured, read through its driver, and its devices
//! are listed and driven through their traits like the Airzone zones.

mod support;

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use breezone_server::config::Config;
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

async fn serve(router: Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

#[derive(Clone)]
struct Fake {
    relay: Arc<Mutex<bool>>,
    /// Wh the meter counts at each reading.
    step: Arc<AtomicU64>,
    counted: Arc<AtomicU64>,
}

/// A Shelly Pro 3EM with one relay, answering its local RPC API.
async fn fake_shelly(relay: Arc<Mutex<bool>>) -> u16 {
    fake_shelly_counting(relay, Arc::new(AtomicU64::new(0))).await
}

async fn fake_shelly_counting(relay: Arc<Mutex<bool>>, step: Arc<AtomicU64>) -> u16 {
    let router = Router::new()
        .route("/rpc/Shelly.GetDeviceInfo", get(|| async { Json(json!({"id": "shellypro3em-a1b2", "app": "Pro3EM", "ver": "1.4.4", "gen": 2})) }))
        .route(
            "/rpc/Shelly.GetStatus",
            get(|State(f): State<Fake>| async move {
                let wh = f.counted.fetch_add(f.step.load(Ordering::SeqCst), Ordering::SeqCst) as f64;
                Json(json!({
                    "em:0": {"id": 0, "a_act_power": 1120.4, "b_act_power": 640.0, "c_act_power": 650.1, "total_act_power": 2410.5, "a_voltage": 232.1},
                    "emdata:0": {"id": 0, "total_act": 1234567.0 + wh, "total_act_ret": 45678.0},
                    "switch:0": {"id": 0, "output": *f.relay.lock().unwrap(), "apower": 0.0, "aenergy": {"total": 900.0}},
                    "sys": {"uptime": 10}
                }))
            }),
        )
        .route(
            "/rpc/Switch.Set",
            get(|State(f): State<Fake>, Query(q): Query<HashMap<String, String>>| async move {
                *f.relay.lock().unwrap() = q.get("on").map(String::as_str) == Some("true");
                Json(json!({"was_on": false}))
            }),
        )
        .with_state(Fake { relay, step, counted: Arc::new(AtomicU64::new(0)) });
    serve(router).await
}

struct Server {
    base: String,
    http: reqwest::Client,
    state: breezone_server::AppState,
}

impl Server {
    async fn start() -> (Server, String) {
        Self::start_with(|_| {}, false).await
    }

    /// `read`: the sources are read and their history written in the background.
    async fn start_with(tune: impl FnOnce(&mut Config), read: bool) -> (Server, String) {
        let dir = std::env::temp_dir().join(format!("breezone-drivers-{}-{}", std::process::id(), rand_suffix()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cfg = support::config(&dir);
        cfg.scan_port = 9;
        tune(&mut cfg);
        let (read_every, record_every) = (cfg.device_read_ms, cfg.history_interval_secs as u64);
        let state = breezone_server::init_state(cfg).await.unwrap();
        if read {
            use std::time::Duration;
            tokio::spawn(state.drivers.clone().run(Duration::from_millis(read_every), Duration::from_secs(record_every), None, 9, chrono_tz::Europe::Paris));
        }
        let port = serve(breezone_server::app(state.clone())).await;
        let server = Server { base: format!("http://127.0.0.1:{port}"), http: reqwest::Client::new(), state };
        let (_, v) = server.call("POST", "/api/setup", None, Some(json!({"username":"admin","password":"motdepasse1"}))).await;
        (server, v["access_token"].as_str().unwrap().to_string())
    }

    async fn call(&self, method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = self.http.request(method.parse().unwrap(), format!("{}{path}", self.base));
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status();
        (status, serde_json::from_str(&resp.text().await.unwrap()).unwrap_or(Value::Null))
    }
}

fn rand_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("{}-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::SeqCst))
}

#[tokio::test]
async fn a_shelly_source_provides_devices_driven_through_their_traits() {
    let relay = Arc::new(Mutex::new(false));
    let shelly = fake_shelly(relay.clone()).await;
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());

    // The drivers and their configuration form.
    let (_, drivers) = server.call("GET", "/api/drivers", t, None).await;
    let d = drivers.as_array().unwrap().iter().find(|d| d["id"] == "shelly").unwrap();
    assert_eq!(d["config"][0]["name"], "host");

    // A source is checked, then read at once.
    let (s, _) = server.call("POST", "/api/sources", t, Some(json!({"driver":"shelly","name":"Tableau","config":{"host":"evil.example/x"}}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = server.call("POST", "/api/sources", t, Some(json!({"driver":"nope","name":"x","config":{}}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, source) = server.call("POST", "/api/sources", t, Some(json!({"driver":"shelly","name":"Tableau","config":{"host": format!("127.0.0.1:{shelly}")}}))).await;
    assert_eq!(s, StatusCode::CREATED, "{source}");
    assert_eq!(source["status"]["state"], "online", "{source}");
    assert_eq!(source["status"]["model"], "Shelly Pro 3EM (triphasé)");
    assert_eq!(source["devices"], 2);
    // Added by its address, it learns the identity of its hardware (to find it again if it moves).
    let (_, sources) = server.call("GET", "/api/sources", t, None).await;
    assert_eq!(sources[0]["config"]["device_id"], "shellypro3em-a1b2", "{sources}");

    // Its devices: a three-phase meter and a relay, with their state.
    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let devices = devices.as_array().unwrap().clone();
    let meter = devices.iter().find(|d| d["reference"] == "em:0").unwrap().clone();
    assert_eq!(meter["source"], "shelly");
    assert_eq!(meter["traits"], json!(["energy.power@1", "energy.meter@1"]));
    assert_eq!(meter["state"]["power"], 2410.5);
    assert_eq!(meter["state"]["energy_in"], 1234.567);
    assert_eq!(meter["name"], "Pro 3EM compteur");
    let relay_dev = devices.iter().find(|d| d["reference"] == "switch:0").unwrap().clone();
    assert_eq!(relay_dev["state"]["on"], false);
    let relay_id = relay_dev["id"].as_i64().unwrap();
    let actions = format!("/api/devices/{relay_id}/actions");

    // The generic action switches the relay on the hardware.
    let (s, d) = server.call("POST", &actions, t, Some(json!({"trait":"switch.relay","action":"set","params":{"on":true}}))).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert!(*relay.lock().unwrap());
    assert_eq!(d["state"]["on"], true, "read again after the action");

    // Never a half-applied action: unknown parameter, missing or mistyped one, foreign action.
    let (s, v) = server.call("POST", &actions, t, Some(json!({"trait":"switch.relay","action":"set","params":{"on":true,"delay":5}}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(v["code"], "unsupported");
    let (s, _) = server.call("POST", &actions, t, Some(json!({"trait":"switch.relay","action":"set","params":{}}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = server.call("POST", &actions, t, Some(json!({"trait":"switch.relay","action":"set","params":{"on":"yes"}}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = server.call("POST", &format!("/api/devices/{}/actions", meter["id"]), t, Some(json!({"trait":"switch.relay","action":"set","params":{"on":true}}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "the meter has no relay");

    // Roles of the energy measures (energy page): the meter is the whole home, the relay's own
    // measure is the consumption of a device.
    let meter_id = meter["id"].as_i64().unwrap();
    let (s, d) = server.call("PUT", &format!("/api/devices/{meter_id}"), t, Some(json!({"role":"grid"}))).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(d["role"], "grid");
    let (s, d) = server.call("PUT", &format!("/api/devices/{relay_id}"), t, Some(json!({"role":"consumption","measures_device_id": meter_id}))).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(d["measures"]["device_id"], meter_id);
    let (s, _) = server.call("PUT", &format!("/api/devices/{relay_id}"), t, Some(json!({"role":"consumption","measures_device_id": relay_id}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "not itself");
    let (s, _) = server.call("PUT", &format!("/api/devices/{meter_id}"), t, Some(json!({"role":"magic"}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // A production only points to the solar inverter it measures; a battery to nothing.
    let (s, _) = server.call("PUT", &format!("/api/devices/{meter_id}"), t, Some(json!({"role":"solar","measures_device_id": relay_id}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "the relay is not a solar inverter");
    let (_, d) = server.call("PUT", &format!("/api/devices/{meter_id}"), t, Some(json!({"role":"battery","measures_device_id": relay_id}))).await;
    assert_eq!(d["role"], "battery");
    assert_eq!(d["measures"]["device_id"], Value::Null);

    // A user given the devices read-only sees them but neither drives them nor manages the sources.
    server.call("POST", "/api/users", t, Some(json!({"username":"bob","password":"motdepasse1","role":"user","devices":[{"scope":"all","permission":"read"}]}))).await;
    let (_, v) = server.call("POST", "/api/auth/login", None, Some(json!({"username":"bob","password":"motdepasse1"}))).await;
    let bob = v["access_token"].as_str().unwrap().to_string();
    let (_, seen) = server.call("GET", "/api/devices", Some(&bob), None).await;
    assert_eq!(seen.as_array().unwrap().len(), 2);
    assert!(seen.as_array().unwrap().iter().all(|d| d["can_control"] == false), "{seen}");
    let (_, mine) = server.call("GET", "/api/devices", t, None).await;
    assert!(mine.as_array().unwrap().iter().all(|d| d["can_control"] == true), "{mine}");
    let (s, _) = server.call("POST", &actions, Some(&bob), Some(json!({"trait":"switch.relay","action":"set","params":{"on":false}}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = server.call("GET", "/api/sources", Some(&bob), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // A source that does not answer is reported, and its devices go with it when removed.
    let (_, dead) = server.call("POST", "/api/sources", t, Some(json!({"driver":"shelly","name":"Garage","config":{"host":"127.0.0.1:9"}}))).await;
    assert_eq!(dead["status"]["state"], "offline", "{dead}");
    let id = source["id"].as_i64().unwrap();
    let (s, _) = server.call("DELETE", &format!("/api/sources/{id}"), t, None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    assert!(devices.as_array().unwrap().iter().all(|d| d["source_id"] != id), "{devices}");
}

#[tokio::test]
async fn the_measures_have_a_history_and_make_the_energy_of_the_home() {
    let step = Arc::new(AtomicU64::new(1));
    let shelly = fake_shelly_counting(Arc::new(Mutex::new(false)), step.clone()).await;
    // Read often, a history point every second.
    let tune = |cfg: &mut Config| {
        cfg.device_read_ms = 200;
        cfg.history_interval_secs = 1;
    };
    let (server, token) = Server::start_with(tune, true).await;
    let t = Some(token.as_str());
    let (s, source) = server.call("POST", "/api/sources", t, Some(json!({"driver":"shelly","name":"Tableau","config":{"host": format!("127.0.0.1:{shelly}")}}))).await;
    assert_eq!(s, StatusCode::CREATED);
    let source = source["id"].as_i64().unwrap();

    // Nothing is shown until the measures have a role.
    let (_, live) = server.call("GET", "/api/energy/live", t, None).await;
    assert_eq!(live["roles"]["grid"], false, "{live}");
    assert_eq!(live["home"], Value::Null);

    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let id = |reference: &str| devices.as_array().unwrap().iter().find(|d| d["reference"] == reference).unwrap()["id"].as_i64().unwrap();
    let (meter, relay) = (id("em:0"), id("switch:0"));
    server.call("PUT", &format!("/api/devices/{meter}"), t, Some(json!({"role":"grid"}))).await;
    server.call("PUT", &format!("/api/devices/{relay}"), t, Some(json!({"role":"consumption","name":"Pompe"}))).await;

    let (_, live) = server.call("GET", "/api/energy/live", t, None).await;
    assert_eq!((live["roles"]["grid"].clone(), live["roles"]["solar"].clone()), (json!(true), json!(false)), "{live}");
    assert_eq!(live["grid"], 2410.5);
    assert_eq!(live["home"], 2410.5);
    assert_eq!(live["solar"], Value::Null);
    assert_eq!(live["consumers"][0]["name"], "Pompe");
    assert_eq!(live["other"], 2410.5);

    tokio::time::sleep(std::time::Duration::from_millis(3500)).await;

    // The history of the meter: its power (mean), its counter (last value).
    let (s, h) = server.call("GET", &format!("/api/devices/{meter}/history?hours=1&points=60"), t, None).await;
    assert_eq!(s, StatusCode::OK, "{h}");
    assert_eq!(h["bucket"], 60);
    assert_eq!(h["series"]["power"][0][1], 2410.5, "{h}");
    assert!(h["series"]["energy_in"][0][1].as_f64().unwrap() > 1234.567, "{h}");
    // Over a given period, with its own buckets.
    let from = h["series"]["power"][0][0].as_i64().unwrap() - 3600;
    let (s, p) = server.call("GET", &format!("/api/devices/{meter}/history?from={from}&until={}&bucket=900", from + 7200), t, None).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!(p["bucket"], 900);
    assert_eq!(p["series"]["power"][0][1], 2410.5, "{p}");
    let (s, _) = server.call("GET", &format!("/api/devices/{meter}/history?from={from}"), t, None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = server.call("GET", "/api/devices/999999/history", t, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Its counter went up: energy drawn from the grid today, used by the home. It stops counting
    // and a history point records its last value, so the day and the days read the same energy.
    // Read now (its module reads every 5 s) until the day has energy drawn from the grid, then it
    // stops counting and a history point records its last value: until two readings of the days
    // agree. Bounded in time, whatever the speed of the machine.
    let days_now = || async { server.call("GET", "/api/energy/days?days=3", t, None).await.1 };
    let mut days = Value::Null;
    for _ in 0..60 {
        server.state.drivers.poll(source).await;
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        days = days_now().await;
        if days[2]["imported"].as_f64().is_some_and(|e| e > 0.0) {
            break;
        }
    }
    step.store(0, Ordering::SeqCst);
    server.state.drivers.poll(source).await;
    for _ in 0..60 {
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
        let again = days_now().await;
        if again == days {
            break;
        }
        days = again;
    }
    let days = days.as_array().unwrap();
    assert_eq!(days.len(), 3);
    let today = days.last().unwrap();
    assert!(today["imported"].as_f64().unwrap() > 0.0, "{today}");
    assert_eq!(today["consumption"], today["imported"]);
    assert_eq!(today["production"], Value::Null, "no solar measure");
    assert_eq!(today["consumers"][0]["name"], "Pompe");
    assert_eq!(days[0]["imported"], 0.0, "no reading two days ago");

    let (s, day) = server.call("GET", "/api/energy/day", t, None).await;
    assert_eq!(s, StatusCode::OK, "{day}");
    assert_eq!(day["bucket"], 900);
    let points = day["points"].as_array().unwrap();
    assert!((92..=100).contains(&points.len()));
    assert!(points.iter().any(|p| p["grid"] == 2410.5), "{day}");
    assert_eq!(day["totals"], *today);
    let pump = &day["lines"]["consumers"][0];
    assert_eq!(pump["name"], "Pompe", "{day}");
    assert_eq!(pump["power"].as_array().unwrap().len(), points.len(), "a value per point");
    assert!(pump["power"].as_array().unwrap().iter().any(|p| p.is_number()), "the pump read: {day}");
    assert!(day["lines"]["other"].as_array().unwrap().contains(&json!(2410.5)), "the rest of the home: {day}");
    let (s, period) = server.call("GET", "/api/energy/period?days=7&bucket=86400", t, None).await;
    assert_eq!(s, StatusCode::OK, "{period}");
    assert_eq!(period["bucket"], 86_400);
    let n = period["points"].as_array().unwrap().len();
    assert_eq!(n, 7, "a point a day");
    assert!(period["lines"]["consumers"].as_array().unwrap().iter().all(|c| c["power"].as_array().unwrap().len() == n), "{period}");
    let (s, _) = server.call("GET", "/api/energy/day?date=demain", t, None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

/// A V2C Trydan answering its local API; while charging, each reading adds 0.5 kWh to the session.
async fn fake_trydan(data: Arc<Mutex<Value>>) -> u16 {
    use axum::extract::Path;
    let router = Router::new()
        .route(
            "/RealTimeData",
            get(|State(d): State<Arc<Mutex<Value>>>| async move {
                let mut d = d.lock().unwrap();
                if d["ChargeState"] == 2 && d["Paused"] == 0 {
                    d["ChargeEnergy"] = json!(d["ChargeEnergy"].as_f64().unwrap() + 0.5);
                }
                Json(d.clone())
            }),
        )
        .route(
            "/write/{kv}",
            get(|State(d): State<Arc<Mutex<Value>>>, Path(kv): Path<String>| async move {
                let (k, v) = kv.split_once('=').unwrap();
                d.lock().unwrap()[k] = json!(v.parse::<i64>().unwrap());
                "OK"
            }),
        )
        .with_state(data);
    serve(router).await
}

#[tokio::test]
async fn a_trydan_charges_with_a_maximum_and_stops_once_its_energy_is_added() {
    let data = Arc::new(Mutex::new(json!({"ID":"XY99R6","FirmwareVersion":"2.5.1","ChargeState":0,"ChargeMode":0,"ChargePower":0.0,"VoltageInstallation":222,
        "ChargeEnergy":0.0,"ChargeTime":0,"Paused":0,"Locked":0,"Intensity":0,"IntensityMeasure_L1":0.0,"Dynamic":1,"MinIntensity":6,"MaxIntensity":32})));
    let trydan = fake_trydan(data.clone()).await;
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());

    let (s, source) =
        server.call("POST", "/api/sources", t, Some(json!({"driver":"trydan","name":"Borne","config":{"host": format!("127.0.0.1:{trydan}"), "device_id": "XY99R6"}}))).await;
    assert_eq!(s, StatusCode::CREATED, "{source}");
    assert_eq!(source["status"]["state"], "online", "{source}");
    assert_eq!(source["status"]["model"], "V2C Trydan (monophasé · 6–32 A)");
    let refresh = format!("/api/sources/{}/refresh", source["id"]);

    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let charger = devices.as_array().unwrap().iter().find(|d| d["source"] == "trydan").unwrap().clone();
    assert_eq!(charger["traits"], json!(["ev.charger@1", "energy.power@1"]));
    assert_eq!(charger["state"]["status"], "available");
    assert_eq!(charger["state"]["auto_limit"], true);
    // A charger is a consumption of the home without being given the role, even when idle.
    let (_, live) = server.call("GET", "/api/energy/live", t, None).await;
    assert_eq!(live["roles"]["consumption"], true, "{live}");
    assert_eq!(live["consumers"], json!([{"name": "Trydan", "device_id": null, "room_id": null, "power": 0.0}]), "{live}");
    let actions = format!("/api/devices/{}/actions", charger["id"]);

    // Out of range, unknown parameter: nothing is written.
    let (s, _) = server.call("POST", &actions, t, Some(json!({"trait":"ev.charger","action":"start","params":{"limit":40}}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = server.call("POST", &actions, t, Some(json!({"trait":"ev.charger","action":"start","params":{"until":"07:00"}}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(data.lock().unwrap()["Dynamic"], 1);

    // Start at 10 A at most, for 1 kWh: Breezone takes the current over from the charger.
    let (s, d) = server.call("POST", &actions, t, Some(json!({"trait":"ev.charger","action":"start","params":{"limit":10,"energy":1.0}}))).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    {
        let d = data.lock().unwrap();
        assert_eq!((d["Dynamic"].clone(), d["Intensity"].clone(), d["Paused"].clone()), (json!(0), json!(10), json!(0)));
    }
    assert_eq!(d["state"]["limit"], 10);
    assert_eq!(d["state"]["energy_goal"], 1.0);

    // The car charges: 0.5 kWh per reading; at 1 kWh Breezone pauses the charger.
    data.lock().unwrap()["ChargeState"] = json!(2);
    for _ in 0..3 {
        server.call("POST", &refresh, t, None).await;
    }
    assert_eq!(data.lock().unwrap()["Paused"], 1, "stopped once 1 kWh is added");
    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let charger = devices.as_array().unwrap().iter().find(|d| d["source"] == "trydan").unwrap().clone();
    assert_eq!(charger["state"]["paused"], true);
    assert_eq!(charger["state"]["energy_goal"], Value::Null, "the goal is over");

    // Started again without a goal, then stopped by hand.
    server.call("POST", &actions, t, Some(json!({"trait":"ev.charger","action":"start","params":{}}))).await;
    assert_eq!(data.lock().unwrap()["Paused"], 0);
    let (s, _) = server.call("POST", &actions, t, Some(json!({"trait":"ev.charger","action":"stop","params":{}}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(data.lock().unwrap()["Paused"], 1);
    let (s, _) = server.call("POST", &actions, t, Some(json!({"trait":"ev.charger","action":"lock","params":{"locked":true}}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(data.lock().unwrap()["Locked"], 1);
}

/// What happened on 2026-11-29: a charge asked now on a Trydan whose own schedule was on never
/// started (the charger keeps to its hours, and its power profiles held it at 1.4 kW). They are
/// switched off for the charge now and, since 2026-12-10, stay off after it: Breezone ignores the
/// app of the charger. Switched on by hand from Breezone, the charger is left to its app.
#[tokio::test]
async fn a_charge_now_switches_the_own_schedule_of_the_charger_off_for_good() {
    let data = Arc::new(Mutex::new(json!({"ID":"XY99R6","FirmwareVersion":"2.5.1","ChargeState":1,"ChargeMode":0,"ChargePower":0.0,"VoltageInstallation":222,
        "ChargeEnergy":0.0,"ChargeTime":0,"Paused":0,"Locked":0,"Intensity":0,"IntensityMeasure_L1":0.0,"Dynamic":1,"Timer":1,"DynamicPowerMode":0,"MinIntensity":6,"MaxIntensity":32})));
    let trydan = fake_trydan(data.clone()).await;
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());
    server.call("POST", "/api/sources", t, Some(json!({"driver":"trydan","name":"Borne","config":{"host": format!("127.0.0.1:{trydan}")}}))).await;
    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let charger = devices.as_array().unwrap().iter().find(|d| d["source"] == "trydan").unwrap().clone();
    let id = charger["id"].as_i64().unwrap();
    let now = format!("/api/devices/{id}/charging/now");
    let refresh = format!("/api/sources/{}/refresh", charger["source_id"]);

    let (s, view) = server.call("POST", &now, t, Some(json!({}))).await;
    assert_eq!(s, StatusCode::OK, "{view}");
    assert_eq!(data.lock().unwrap()["Timer"], 0, "off for the charge now");
    assert_eq!(data.lock().unwrap()["DynamicPowerMode"], 1, "its power profiles too, its regulation kept");
    assert_eq!(data.lock().unwrap()["Dynamic"], 1);
    let (s, _) = server.call("DELETE", &now, t, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(data.lock().unwrap()["Timer"], 0, "not switched on again once it is over");
    assert_eq!(data.lock().unwrap()["DynamicPowerMode"], 1);

    // Switched on by hand during a charge now: the charge now is over, the app decides.
    server.call("POST", &refresh, t, None).await;
    server.call("POST", &now, t, Some(json!({}))).await;
    let (s, _) = server.call("POST", &format!("/api/devices/{id}/actions"), t, Some(json!({"trait":"ev.charger","action":"set_timer","params":{"on":true}}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(data.lock().unwrap()["Timer"], 1);
    let (_, view) = server.call("GET", &format!("/api/devices/{id}/charging"), t, None).await;
    assert_eq!((view["mode"].as_str(), &view["now"]), (Some("free"), &Value::Null), "{view}");
}

/// Protobuf fields, encoded the way a Hoymiles DTU does.
fn pb(fields: &[(u32, PbValue)]) -> Vec<u8> {
    fn varint(out: &mut Vec<u8>, mut n: u64) {
        loop {
            let b = (n & 0x7f) as u8;
            n >>= 7;
            if n == 0 {
                out.push(b);
                return;
            }
            out.push(b | 0x80);
        }
    }
    let mut out = vec![];
    for (f, v) in fields {
        match v {
            PbValue::Int(n) => {
                varint(&mut out, u64::from(*f) << 3);
                varint(&mut out, *n as u64);
            }
            PbValue::Bytes(b) => {
                varint(&mut out, (u64::from(*f) << 3) | 2);
                varint(&mut out, b.len() as u64);
                out.extend_from_slice(b);
            }
        }
    }
    out
}

enum PbValue {
    Int(i64),
    Bytes(Vec<u8>),
}

fn hm_frame(command: [u8; 2], payload: &[u8]) -> Vec<u8> {
    let mut crc = 0xffffu16;
    for b in payload {
        crc ^= u16::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xa001 } else { crc >> 1 };
        }
    }
    let mut out = b"HM".to_vec();
    out.extend_from_slice(&command);
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&crc.to_be_bytes());
    out.extend_from_slice(&(payload.len() as u16 + 10).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// A Hoymiles DTU-W100 with one HMS-1600-4T and four panels (the values of a real one). Counts
/// the requests it gets.
async fn fake_dtu(requests: Arc<AtomicU64>) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use PbValue::{Bytes, Int};
    let serial = 19123694208274i64;
    let dtu = pb(&[(2, Int(1537)), (11, Bytes(b"2.3.0.0-dev".to_vec()))]);
    let app_info = pb(&[(1, Bytes(b"4133A0054CBB".to_vec())), (4, Int(4)), (8, Bytes(dtu)), (11, Bytes(pb(&[(2, Int(serial))])))]);
    let sgs = pb(&[(1, Int(serial)), (3, Int(2322)), (4, Int(5000)), (5, Int(4869)), (7, Int(209)), (9, Int(251)), (12, Int(1))]);
    let panel = |port: i64, w: i64, total: i64, day: i64| Bytes(pb(&[(1, Int(serial)), (2, Int(port)), (3, Int(402)), (4, Int(390)), (5, Int(w)), (6, Int(total)), (7, Int(day))]));
    let real = pb(&[
        (1, Bytes(b"4133A0054CBB".to_vec())),
        (3, Int(1)),
        (9, Bytes(sgs)),
        (11, panel(1, 1571, 1176763, 338)),
        (11, panel(2, 1562, 1176453, 337)),
        (11, panel(3, 996, 957769, 224)),
        (11, panel(4, 995, 956530, 224)),
    ]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else { return };
            requests.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 512];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let answer = match buf.get(2..4) {
                Some([0xa3, 0x01]) if n >= 10 => hm_frame([0xa2, 0x01], &app_info),
                Some([0xa3, 0x11]) if n >= 10 => hm_frame([0xa2, 0x11], &real),
                _ => continue,
            };
            let _ = socket.write_all(&answer).await;
        }
    });
    port
}

#[tokio::test]
async fn a_hoymiles_dtu_gives_its_inverter_and_panels() {
    let requests = Arc::new(AtomicU64::new(0));
    let dtu = fake_dtu(requests.clone()).await;
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());

    let (s, source) = server
        .call("POST", "/api/sources", t, Some(json!({"driver":"hoymiles","name":"Solaire","config":{"host": format!("127.0.0.1:{dtu}"), "device_id": "4133A0054CBB"}})))
        .await;
    assert_eq!(s, StatusCode::CREATED, "{source}");
    assert_eq!(source["status"]["state"], "online", "{source}");
    assert_eq!(source["status"]["model"], "Hoymiles DTU-W100/DTU-Lite-S (1 micro-onduleur · 4 panneaux)");
    assert_eq!(source["status"]["firmware"], "2.3.0.0-dev");
    assert_eq!(source["devices"], 5);

    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let devices: Vec<Value> = devices.as_array().unwrap().iter().filter(|d| d["source"] == "hoymiles").cloned().collect();
    let inverter = devices.iter().find(|d| d["kind"] == "solar.inverter").unwrap();
    assert_eq!(inverter["name"], "HMS-1600/1800/2000-4T (0512)");
    assert_eq!(inverter["traits"], json!(["energy.power@1", "solar.inverter@1"]));
    assert_eq!(inverter["state"]["power"], 486.9);
    assert_eq!(inverter["state"]["energy_today"], 1.123);
    assert_eq!(inverter["state"]["temperature"], 25.1);
    let panel = devices.iter().find(|d| d["reference"] == "pv:116495000512:1").unwrap();
    assert_eq!(panel["name"], "Panneau 1 (0512)");
    assert_eq!((panel["state"]["power"].clone(), panel["state"]["energy_total"].clone()), (json!(157.1), json!(1176.763)));

    // Read only: nothing to drive.
    let (s, _) = server.call("POST", &format!("/api/devices/{}/actions", inverter["id"]), t, Some(json!({"trait":"switch.relay","action":"set","params":{"on":false}}))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    // An inverter is the solar production of the home without being told.
    let (_, live) = server.call("GET", "/api/energy/live", t, None).await;
    assert_eq!(live["roles"]["solar"], true, "{live}");
    assert_eq!(live["solar"], 486.9, "{live}");

    // A meter on the inverter's line measures it: both count once, through the meter.
    let shelly = fake_shelly(Arc::new(Mutex::new(false))).await;
    server.call("POST", "/api/sources", t, Some(json!({"driver":"shelly","name":"Tableau","config":{"host": format!("127.0.0.1:{shelly}")}}))).await;
    let (_, all) = server.call("GET", "/api/devices", t, None).await;
    let meter = all.as_array().unwrap().iter().find(|d| d["reference"] == "em:0").unwrap()["id"].as_i64().unwrap();
    // A production that does not say what it measures may measure the inverter: counted once.
    server.call("PUT", &format!("/api/devices/{meter}"), t, Some(json!({"role":"solar"}))).await;
    let (_, live) = server.call("GET", "/api/energy/live", t, None).await;
    assert_eq!(live["solar"], 2410.5, "{live}");
    // Unless the inverter is told to count as well (another installation).
    server.call("PUT", &format!("/api/devices/{}", inverter["id"]), t, Some(json!({"role":"solar"}))).await;
    let (_, live) = server.call("GET", "/api/energy/live", t, None).await;
    assert_eq!(live["solar"], 2897.4, "{live}");
    server.call("PUT", &format!("/api/devices/{}", inverter["id"]), t, Some(json!({"role":null}))).await;
    let (s, d) = server.call("PUT", &format!("/api/devices/{meter}"), t, Some(json!({"role":"solar","measures_device_id": inverter["id"]}))).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(d["measures"]["device_id"], inverter["id"]);
    let (_, live) = server.call("GET", "/api/energy/live", t, None).await;
    assert_eq!(live["solar"], 2410.5, "the meter, not meter + inverter: {live}");
    // Given as the consumption of the inverter, the meter is still its production.
    server.call("PUT", &format!("/api/devices/{meter}"), t, Some(json!({"role":"consumption","measures_device_id": inverter["id"]}))).await;
    let (_, live) = server.call("GET", "/api/energy/live", t, None).await;
    assert_eq!(live["solar"], 2410.5, "{live}");
    assert_eq!(live["consumers"], json!([]), "{live}");

    // The DTU is not read again before its 30 s (the runtime asks every 5 s).
    let before = requests.load(Ordering::SeqCst);
    let (_, sources) = server.call("GET", "/api/sources", t, None).await;
    assert_eq!(sources[0]["status"]["state"], "online");
    assert_eq!(requests.load(Ordering::SeqCst), before);
}

#[tokio::test]
async fn a_lost_source_is_found_again_at_its_new_address() {
    use breezone_server::discovery::Product;
    let shelly = fake_shelly(Arc::new(Mutex::new(false))).await;
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());
    // Its address changed: nothing answers at the old one any more.
    let (_, source) =
        server.call("POST", "/api/sources", t, Some(json!({"driver":"shelly","name":"Tableau","config":{"host":"127.0.0.1:9","device_id":"shellypro3em-a1b2"}}))).await;
    assert_eq!(source["status"]["state"], "offline", "{source}");
    let id = source["id"].as_i64().unwrap();
    let product = |device_id: &str| Product {
        brand: "shelly",
        driver: "shelly",
        model: "Shelly Pro 3EM".into(),
        host: format!("127.0.0.1:{shelly}"),
        port: 80,
        mac: None,
        device_id: Some(device_id.into()),
        firmware: None,
        note: None,
        supported: true,
        flags: 0,
        install: None,
    };

    // Another Shelly on the network is not it.
    assert!(server.state.drivers.relocate(&[product("shellyplus1pm-ffff")], &[id]).await.is_empty());
    // The same one, elsewhere: the source moves there and reads it at once.
    assert_eq!(server.state.drivers.relocate(&[product("shellypro3em-a1b2")], &[id]).await, vec![id]);
    let (_, sources) = server.call("GET", "/api/sources", t, None).await;
    assert_eq!(sources[0]["config"]["host"], format!("127.0.0.1:{shelly}"), "{sources}");
    assert_eq!(sources[0]["status"]["state"], "online", "{sources}");
    let (_, events) = server.call("GET", "/api/events", t, None).await;
    assert!(events.to_string().contains("127.0.0.1:9"), "the move is in the activity: {events}");
}

#[derive(Clone, Default)]
struct HueBridge {
    pressed: Arc<Mutex<bool>>,
    lights: Arc<Mutex<Value>>,
    /// Scenes recalled: (group, scene).
    recalled: Arc<Mutex<Vec<(String, String)>>>,
}

/// A Hue bridge (local API v1) with a color light and a dimmable one.
async fn fake_hue(bridge: HueBridge) -> u16 {
    use axum::extract::Path;
    use axum::routing::{post, put};
    *bridge.lights.lock().unwrap() = json!({
        "1": {"name": "Plafonnier", "type": "Extended color light", "state": {"on": true, "bri": 127, "ct": 366, "xy": [0.4573, 0.41], "colormode": "ct", "hue": 8418, "sat": 140, "reachable": true},
              "capabilities": {"control": {"ct": {"min": 153, "max": 500}}}},
        "2": {"name": "Lampe de chevet", "type": "Dimmable light", "state": {"on": false, "bri": 254, "reachable": true}}
    });
    let config = json!({"name": "Hue Bridge", "bridgeid": "001788FFFE6DBD26", "modelid": "BSB002", "swversion": "1978688000", "apiversion": "1.78.0"});
    let c1 = config.clone();
    let router = Router::new()
        .route("/api/config", get(move || async move { Json(c1) }))
        .route(
            "/api",
            post(|State(b): State<HueBridge>| async move {
                if *b.pressed.lock().unwrap() {
                    Json(json!([{"success": {"username": "Breezone-key-1234"}}]))
                } else {
                    Json(json!([{"error": {"type": 101, "address": "", "description": "link button not pressed"}}]))
                }
            }),
        )
        .route(
            "/api/{key}/config",
            get(move |Path(key): Path<String>| async move {
                if key == "Breezone-key-1234" {
                    Json(config)
                } else {
                    Json(json!([{"error": {"type": 1}}]))
                }
            }),
        )
        .route("/api/{key}/lights", get(|State(b): State<HueBridge>| async move { Json(b.lights.lock().unwrap().clone()) }))
        .route(
            "/api/{key}/groups",
            get(|| async {
                Json(json!({
                    "1": {"name": "Salon", "type": "Room", "lights": ["1"]},
                    "2": {"name": "Chambre", "type": "Room", "lights": ["2"]},
                    "3": {"name": "Tout", "type": "Zone", "lights": ["1", "2"]}
                }))
            }),
        )
        .route(
            "/api/{key}/scenes",
            get(|| async {
                Json(json!({
                    "abc-1": {"name": "Lecture", "type": "GroupScene", "group": "1", "lights": ["1"], "recycle": false},
                    "abc-2": {"name": "Nuit", "type": "LightScene", "lights": ["1", "2"], "recycle": false},
                    "tmp-9": {"name": "temp", "type": "LightScene", "lights": ["1"], "recycle": true}
                }))
            }),
        )
        .route(
            "/api/{key}/scenes/{id}",
            get(|Path((_, id)): Path<(String, String)>| async move {
                Json(if id == "abc-1" { json!({"name": "Lecture", "type": "GroupScene", "group": "1"}) } else { json!({"name": "Nuit", "type": "LightScene"}) })
            }),
        )
        .route(
            "/api/{key}/groups/{group}/action",
            put(|State(b): State<HueBridge>, Path((_, group)): Path<(String, String)>, Json(cmd): Json<Value>| async move {
                b.recalled.lock().unwrap().push((group, cmd["scene"].as_str().unwrap_or_default().to_string()));
                Json(json!([{"success": cmd}]))
            }),
        )
        .route(
            "/api/{key}/lights/{id}/state",
            put(|State(b): State<HueBridge>, Path((_, id)): Path<(String, String)>, Json(cmd): Json<Value>| async move {
                let mut lights = b.lights.lock().unwrap();
                for (k, v) in cmd.as_object().unwrap() {
                    lights[&id]["state"][k] = v.clone();
                    if k == "xy" || k == "ct" {
                        lights[&id]["state"]["colormode"] = json!(k);
                    }
                }
                Json(json!([{"success": cmd}]))
            }),
        )
        .with_state(bridge);
    serve(router).await
}

#[tokio::test]
async fn a_hue_bridge_is_added_with_its_button_and_drives_its_lights() {
    let bridge = HueBridge::default();
    let port = fake_hue(bridge.clone()).await;
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());
    let host = format!("127.0.0.1:{port}");

    // Not without its button.
    let (s, v) = server.call("POST", "/api/modules/hue/pairing", t, Some(json!({"step": "link", "input": {"host": host}, "name": "Philips Hue"}))).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
    assert_eq!(v["code"], "button");
    let (s, _) = server.call("POST", "/api/sources", t, Some(json!({"driver":"hue","name":"x","config":{"host": host}}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "no bridge without its key");

    *bridge.pressed.lock().unwrap() = true;
    let (s, source) = server.call("POST", "/api/modules/hue/pairing", t, Some(json!({"step": "link", "input": {"host": host}, "name": "Philips Hue"}))).await;
    assert_eq!(s, StatusCode::CREATED, "{source}");
    assert_eq!(source["status"]["state"], "online", "{source}");
    assert_eq!(source["status"]["model"], "Philips Hue BSB002 (2 lumières)");
    assert_eq!(source["config"]["device_id"], "001788FFFE6DBD26");
    assert!(!source.to_string().contains("Breezone-key-1234"), "the key is never shown: {source}");

    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let light = |name: &str| devices.as_array().unwrap().iter().find(|d| d["name"] == name).unwrap().clone();
    let ceiling = light("Plafonnier");
    assert_eq!(ceiling["traits"], json!(["light@1"]));
    assert_eq!((ceiling["state"]["on"].clone(), ceiling["state"]["brightness"].clone(), ceiling["state"]["color_temp"].clone()), (json!(true), json!(50), json!(2732)));
    let bedside = light("Lampe de chevet");
    assert_eq!(bedside["state"]["on"], false);
    assert!(bedside["state"].get("color_temp").is_none());

    let act = |id: &Value, params: Value| (format!("/api/devices/{id}/actions"), json!({"trait": "light", "action": "set", "params": params}));
    let (path, body) = act(&bedside["id"], json!({"brightness": 30}));
    let (s, d) = server.call("POST", &path, t, Some(body)).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!((d["state"]["on"].clone(), d["state"]["brightness"].clone()), (json!(true), json!(30)), "a brightness lights it");
    let (path, body) = act(&ceiling["id"], json!({"color": "#ff0000"}));
    let (_, d) = server.call("POST", &path, t, Some(body)).await;
    assert_eq!(d["state"]["mode"], "color");
    assert!(d["state"]["color"].as_str().unwrap().starts_with("#ff"), "{d}");
    let (path, body) = act(&ceiling["id"], json!({"on": false, "flash": true}));
    let (s, _) = server.call("POST", &path, t, Some(body)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "unknown parameter");

    // The rooms of the Hue app: created by name, the lights not in a room yet go in theirs.
    let (_, salon) = server.call("POST", "/api/rooms", t, Some(json!({"name": "salon"}))).await;
    let (s, taken) = server.call("POST", &format!("/api/sources/{}/rooms", source["id"]), t, None).await;
    assert_eq!(s, StatusCode::OK, "{taken}");
    assert_eq!(taken, json!({"created": ["Chambre"], "placed": 2}), "« salon » already exists; a zone is not a room");
    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let light = |name: &str| devices.as_array().unwrap().iter().find(|d| d["name"] == name).unwrap().clone();
    assert_eq!(light("Plafonnier")["room_id"], salon["id"]);
    let (_, again) = server.call("POST", &format!("/api/sources/{}/rooms", source["id"]), t, None).await;
    assert_eq!(again, json!({"created": [], "placed": 0}), "nothing moves twice");

    // Its scenes, without the temporary ones, recalled on their room or on all the lights.
    let (_, scenes) = server.call("GET", "/api/scenes", t, None).await;
    let names: Vec<_> = scenes.as_array().unwrap().iter().map(|s| (s["name"].as_str().unwrap(), s["room"].clone(), s["device_ids"].as_array().unwrap().len())).collect();
    assert_eq!(names, vec![("Nuit", Value::Null, 2), ("Lecture", json!("Salon"), 1)], "{scenes}");
    let (s, _) = server.call("POST", &format!("/api/scenes/{}/abc-1", source["id"]), t, None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = server.call("POST", &format!("/api/scenes/{}/abc-2", source["id"]), t, None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    assert_eq!(*bridge.recalled.lock().unwrap(), vec![("1".into(), "abc-1".into()), ("0".into(), "abc-2".into())]);
    let (s, _) = server.call("POST", &format!("/api/scenes/{}/..%2Fx", source["id"]), t, None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_scene_flashes_a_light_then_puts_it_back_as_it_was() {
    let bridge = HueBridge::default();
    let port = fake_hue(bridge.clone()).await;
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());
    *bridge.pressed.lock().unwrap() = true;
    let (s, source) =
        server.call("POST", "/api/modules/hue/pairing", t, Some(json!({"step": "link", "input": {"host": format!("127.0.0.1:{port}")}, "name": "Philips Hue"}))).await;
    assert_eq!(s, StatusCode::CREATED, "{source}");
    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let ceiling = devices.as_array().unwrap().iter().find(|d| d["name"] == "Plafonnier").unwrap().clone();
    assert_eq!(ceiling["state"]["flash_min_ms"], 50, "a lamp of the bridge flashes");

    // Only the setting of a light lasts a moment, within 50 ms … 1 h.
    let flash = |for_ms: i64| json!({"device_id": ceiling["id"], "trait": "light", "action": "set", "params": {"color": "#ff0000", "brightness": 100}, "for_ms": for_ms, "then": "restore"});
    let (s, _) = server.call("POST", "/api/routines", t, Some(json!({"name": "Trop court", "actions": [flash(10)]}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, routine) = server.call("POST", "/api/routines", t, Some(json!({"name": "Flash rouge", "actions": [flash(50)]}))).await;
    assert!(s.is_success(), "{routine}");
    assert_eq!(routine["actions"][0]["for_ms"], 50);

    let (s, run) = server.call("POST", &format!("/api/routines/{}/run", routine["id"]), t, None).await;
    assert!(s.is_success(), "{run}");
    {
        let lights = bridge.lights.lock().unwrap();
        assert_eq!((lights["1"]["state"]["colormode"].clone(), lights["1"]["state"]["bri"].clone()), (json!("xy"), json!(254)), "red at once: {lights}");
    }
    // Then back as it was: the white and the brightness of before.
    let mut back = false;
    for _ in 0..40 {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let lights = bridge.lights.lock().unwrap();
        if lights["1"]["state"]["colormode"] == "ct" {
            assert_eq!((lights["1"]["state"]["ct"].clone(), lights["1"]["state"]["bri"].clone(), lights["1"]["state"]["on"].clone()), (json!(366), json!(127), json!(true)));
            back = true;
            break;
        }
    }
    assert!(back, "the light went back as it was");
}

/// A Renson Healthbox 3.0 with two rooms; the boosts asked are kept by room.
async fn fake_healthbox(boosts: Arc<Mutex<HashMap<String, Value>>>) -> u16 {
    use axum::extract::Path;
    use axum::routing::{post, put};
    let current = json!({
        "device_type": "HEALTHBOX3", "description": "Healthbox 3.0", "serial": "240205P0173",
        "room": {
            "1": {"name": "Toilettes", "profile_name": "eco", "parameter": {"nominal": {"value": 12.0}, "offset": {"value": 0.0}},
                  "actuator": [{"parameter": {"flow_rate": {"value": 3.0}}}], "sensor": []},
            "2": {"name": "Salle de bains", "profile_name": "health", "parameter": {"nominal": {"value": 16.0}, "offset": {"value": 0.0}},
                  "actuator": [{"parameter": {"flow_rate": {"value": 16.0}}}], "sensor": []}
        },
        "sensor": [{"type": "global air quality index", "parameter": {"index": {"value": 147.0}, "main_pollutant": {"value": "indoor relative humidity"}, "room": {"value": "Salle de bains"}}}]
    });
    let router = Router::new()
        .route("/v2/api/data/current", get(move || async move { Json(current.clone()) }))
        .route("/v2/device", get(|| async { Json(json!({"fan": {"flow": 19.0}, "power": 4.0})) }))
        .route("/v1/global", get(|| async { Json(json!({"firmware version": "2.6.9"})) }))
        .route("/v2/api/api_key/status", get(|| async { Json(json!({"state": "empty"})) }))
        .route("/v2/api/api_key", post(|| async { StatusCode::OK }))
        .route(
            "/v2/api/boost/{room}",
            get(|State(b): State<Arc<Mutex<HashMap<String, Value>>>>, Path(room): Path<String>| async move {
                let b = b.lock().unwrap();
                let on = b.get(&room).is_some_and(|v| v["enable"] == true);
                Json(json!({"default_level": 100.0, "default_timeout": 900, "enable": on, "remaining": if on { 1800 } else { 0 }}))
            })
            .put(|State(b): State<Arc<Mutex<HashMap<String, Value>>>>, Path(room): Path<String>, Json(body): Json<Value>| async move {
                b.lock().unwrap().insert(room, body);
                StatusCode::OK
            }),
        )
        .route("/v2/api/data/current/room/{room}/profile_name", put(|| async { StatusCode::OK }))
        .with_state(boosts);
    serve(router).await
}

#[tokio::test]
async fn a_healthbox_boosts_a_room_and_the_whole_house() {
    let boosts = Arc::new(Mutex::new(HashMap::new()));
    let healthbox = fake_healthbox(boosts.clone()).await;
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());

    let (s, source) = server.call("POST", "/api/sources", t, Some(json!({"driver":"renson","name":"VMC","config":{"host": format!("127.0.0.1:{healthbox}")}}))).await;
    assert_eq!(s, StatusCode::CREATED, "{source}");
    assert_eq!(source["status"]["state"], "online", "{source}");
    assert_eq!(source["status"]["model"], "Renson Healthbox 3.0");
    assert_eq!(source["status"]["firmware"], "2.6.9");

    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let of = |name: &str| devices.as_array().unwrap().iter().find(|d| d["source"] == "renson" && d["name"] == name).unwrap().clone();
    let (unit, bath) = (of("VMC"), of("Salle de bains"));
    assert_eq!(unit["state"]["worst_room"], "Salle de bains");
    assert_eq!(unit["state"]["main_pollutant"], "humidity");
    assert_eq!((bath["state"]["level"].clone(), bath["state"]["profile"].clone()), (json!(100), json!("health")));

    // A room for 30 min, at the unit's own boost level.
    let (s, d) = server.call("POST", &format!("/api/devices/{}/actions", bath["id"]), t, Some(json!({"trait":"ventilation.room","action":"boost","params":{"minutes":30}}))).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(boosts.lock().unwrap()["2"], json!({"enable": true, "level": 100.0, "timeout": 1800}));
    assert_eq!((d["state"]["boost"].clone(), d["state"]["boost_remaining"].clone()), (json!(true), json!(1800)));

    // The whole house, then stopped.
    let unit_actions = format!("/api/devices/{}/actions", unit["id"]);
    let (s, _) = server.call("POST", &unit_actions, t, Some(json!({"trait":"ventilation.unit","action":"boost","params":{"minutes":60}}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(boosts.lock().unwrap()["1"]["timeout"], 3600);
    let (s, _) = server.call("POST", &unit_actions, t, Some(json!({"trait":"ventilation.unit","action":"stop_boost","params":{}}))).await;
    assert_eq!(s, StatusCode::OK);
    assert!(boosts.lock().unwrap().values().all(|b| *b == json!({"enable": false})));

    // A key the unit does not accept.
    let (s, k) = server.call("POST", &format!("/api/sources/{}/key", source["id"]), t, Some(json!({"key": "nope"}))).await;
    assert_eq!(s, StatusCode::OK, "{k}");
    assert_eq!(k["accepted"], false);
}

#[tokio::test]
async fn a_routine_drives_the_devices_of_the_modules() {
    let relay = Arc::new(Mutex::new(true));
    let shelly = fake_shelly(relay.clone()).await;
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());
    server.call("POST", "/api/sources", t, Some(json!({"driver":"shelly","name":"Tableau","config":{"host": format!("127.0.0.1:{shelly}")}}))).await;
    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let relay_id = devices.as_array().unwrap().iter().find(|d| d["reference"] == "switch:0").unwrap()["id"].as_i64().unwrap();

    // An action of the catalog is checked when the routine is saved.
    let off = json!({"device_id": relay_id, "trait": "switch.relay", "action": "set", "params": {"on": false}});
    let (s, _) = server
        .call("POST", "/api/routines", t, Some(json!({"name":"Je pars","actions":[{"device_id": relay_id, "trait": "switch.relay", "action": "set", "params": {"on": "no"}}]})))
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = server
        .call("POST", "/api/routines", t, Some(json!({"name":"Je pars","actions":[{"device_id": 9999, "trait": "switch.relay", "action": "set", "params": {"on": false}}]})))
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "unknown device");
    let later = json!({"device_id": relay_id, "trait": "switch.relay", "action": "set", "params": {"on": true}, "delay_minutes": 30});
    let (s, routine) = server.call("POST", "/api/routines", t, Some(json!({"name":"Je pars","actions":[off, later]}))).await;
    assert_eq!(s, StatusCode::CREATED, "{routine}");
    assert_eq!(routine["actions"][0], off, "{routine}");
    let id = routine["id"].as_i64().unwrap();

    // Run: the relay switches off now, and switches back on in 30 min (a timer).
    let (s, run) = server.call("POST", &format!("/api/routines/{id}/run"), t, None).await;
    assert_eq!(s, StatusCode::OK, "{run}");
    assert_eq!(run["results"], json!([{"ok": true, "error": null}]));
    assert!(!*relay.lock().unwrap());
    let (_, timers) = server.call("GET", "/api/timers", t, None).await;
    let timer = &timers.as_array().unwrap()[0];
    assert_eq!(timer["target"]["kind"], "device", "{timers}");
    assert!(timer["label"].as_str().unwrap().contains("Je pars"), "{timer}");
    sqlx::query("UPDATE timers SET run_at = 0").execute(&server.state.db).await.unwrap();
    breezone_server::timers::run_due(&server.state).await;
    assert!(*relay.lock().unwrap(), "the timer drove the relay");

    // A user given the devices read-only sees the routine but does not run or change it.
    server.call("POST", "/api/users", t, Some(json!({"username":"bob","password":"motdepasse1","role":"user","devices":[{"scope":"all","permission":"read"}]}))).await;
    let (_, v) = server.call("POST", "/api/auth/login", None, Some(json!({"username":"bob","password":"motdepasse1"}))).await;
    let bob = v["access_token"].as_str().unwrap().to_string();
    let (_, seen) = server.call("GET", "/api/routines", Some(&bob), None).await;
    assert_eq!(seen.as_array().unwrap().len(), 1);
    let (s, _) = server.call("POST", &format!("/api/routines/{id}/run"), Some(&bob), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = server.call("DELETE", &format!("/api/routines/{id}"), Some(&bob), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // A timer on the device or on the scene: checked like the routine, run once.
    let on_relay = |on: Value| json!({"delay_minutes": 10, "target": {"kind": "device", "device_id": relay_id, "trait": "switch.relay", "action": "set", "params": {"on": on}}});
    let (s, _) = server.call("POST", "/api/timers", t, Some(on_relay(json!("no")))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "invalid parameters");
    let (s, _) = server.call("POST", "/api/timers", Some(&bob), Some(on_relay(json!(false)))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "read-only");
    let (s, timer) = server.call("POST", "/api/timers", t, Some(on_relay(json!(false)))).await;
    assert_eq!(s, StatusCode::CREATED, "{timer}");
    let (_, seen) = server.call("GET", "/api/timers", Some(&bob), None).await;
    assert_eq!(seen.as_array().unwrap().len(), 1, "bob sees the device");
    let (s, _) = server.call("DELETE", &format!("/api/timers/{}", timer["id"]), Some(&bob), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    sqlx::query("UPDATE timers SET run_at = 0").execute(&server.state.db).await.unwrap();
    breezone_server::timers::run_due(&server.state).await;
    assert!(!*relay.lock().unwrap(), "the timer switched the relay off");

    // A timer on every device of a type (here anywhere in the home), found when it runs.
    let (_, devices) = server.call("GET", "/api/devices", t, None).await;
    let d = devices.as_array().unwrap().iter().find(|d| d["id"] == relay_id).unwrap();
    let traits: Vec<String> = serde_json::from_value(d["traits"].clone()).unwrap();
    let kind = breezone_server::devices::type_of(d["kind"].as_str().unwrap(), &traits);
    let on_all = json!({"delay_minutes": 10, "target": {"kind": "devices", "device_type": kind, "trait": "switch.relay", "action": "set", "params": {"on": true}}});
    let (s, _) = server.call("POST", "/api/timers", Some(&bob), Some(on_all.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "read-only");
    let (s, timer) = server.call("POST", "/api/timers", t, Some(on_all)).await;
    assert_eq!(s, StatusCode::CREATED, "{timer}");
    assert!(timer["label"].as_str().unwrap().contains("(1)"), "{timer}");
    let (s, _) = server
        .call(
            "POST",
            "/api/timers",
            t,
            Some(json!({"delay_minutes": 10, "target": {"kind": "devices", "device_type": "shutter", "room_id": 999, "trait": "cover.position", "action": "set", "params": {}}})),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "no device in this group");
    sqlx::query("UPDATE timers SET run_at = 0").execute(&server.state.db).await.unwrap();
    breezone_server::timers::run_due(&server.state).await;
    assert!(*relay.lock().unwrap(), "the timer switched the relays of the group on");
    *relay.lock().unwrap() = false;

    let (s, timer) = server.call("POST", "/api/timers", t, Some(json!({"delay_minutes": 10, "target": {"kind": "scene", "routine_id": id}}))).await;
    assert_eq!(s, StatusCode::CREATED, "{timer}");
    assert_eq!(timer["label"], "Start the scene “Je pars”");
    let (s, _) = server.call("POST", "/api/timers", Some(&bob), Some(json!({"delay_minutes": 10, "target": {"kind": "scene", "routine_id": id}}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "bob may not run the scene");
    let (s, _) = server.call("POST", "/api/timers", t, Some(json!({"delay_minutes": 10, "target": {"kind": "scene", "routine_id": 9999}}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "unknown scene");
    *relay.lock().unwrap() = true;
    sqlx::query("UPDATE timers SET run_at = 0").execute(&server.state.db).await.unwrap();
    breezone_server::timers::run_due(&server.state).await;
    assert!(!*relay.lock().unwrap(), "the scene ran");
    let (_, timers) = server.call("GET", "/api/timers", t, None).await;
    assert_eq!(timers.as_array().unwrap().len(), 1, "its delayed action is a timer now: {timers}");

    // The day's timeline: the automation starting the scene, every day, and the scene's timer.
    let (s, _) = server
        .call("POST", "/api/automations", t, Some(json!({"name": "Départ", "triggers": [{"kind": "time", "time": "23:59"}], "actions": [{"kind": "scene", "routine_id": id}]})))
        .await;
    assert_eq!(s, StatusCode::CREATED);
    server.call("POST", "/api/timers", t, Some(json!({"delay_minutes": 10, "target": {"kind": "scene", "routine_id": id}}))).await;
    let (s, agenda) = server.call("GET", "/api/agenda?days=2", t, None).await;
    assert_eq!(s, StatusCode::OK, "{agenda}");
    let items = agenda["items"].as_array().unwrap();
    let planned: Vec<_> = items.iter().filter(|i| i["source"] == "automation" && i["name"] == "Départ").collect();
    assert!(!planned.is_empty() && planned.len() <= 2, "{agenda}");
    assert_eq!(planned[0]["trigger"], "time");
    assert_eq!(planned[0]["scene"], "Je pars");
    assert!(!planned[0]["types"].as_array().unwrap().is_empty(), "{agenda}");
    assert!(items.iter().any(|i| i["source"] == "timer" && i["scene"] == "Je pars"), "{agenda}");
    // What each item touches, so that a page shows only the items of the installation chosen.
    assert_eq!(planned[0]["devices"], json!([relay_id]), "{agenda}");
    assert!(items.iter().filter(|i| i["source"] == "timer").all(|i| i["devices"] == json!([relay_id])), "{agenda}");
    let (s, _) = server.call("GET", "/api/agenda?date=demain", t, None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Deleting a scene cancels the timers that would start it.
    server.call("POST", "/api/timers", t, Some(json!({"delay_minutes": 10, "target": {"kind": "scene", "routine_id": id}}))).await;
    let (s, _) = server.call("DELETE", &format!("/api/routines/{id}"), t, None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, timers) = server.call("GET", "/api/timers", t, None).await;
    assert!(timers.as_array().unwrap().iter().all(|t| t["target"]["kind"] != "scene"), "{timers}");
}

/// The modules come from their manifests (docs/roadmap/modules.md, lot L2): listed with their state,
/// loaded only for a source that runs, announced in the capabilities, and paired by steps.
#[tokio::test]
async fn modules_are_listed_and_loaded_only_when_used() {
    let (server, token) = Server::start().await;
    let t = Some(token.as_str());
    let loaded = |v: &Value, id: &str| v.as_array().unwrap().iter().find(|m| m["id"] == id).map(|m| m["loaded"].clone());

    let (code, modules) = server.call("GET", "/api/modules", t, None).await;
    assert_eq!(code, StatusCode::OK, "{modules}");
    let ids: Vec<&str> = modules.as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
    for id in ["shelly", "homekit", "hue", "netatmo", "rte", "weather"] {
        assert!(ids.contains(&id), "{id} in {ids:?}");
    }
    assert_eq!(loaded(&modules, "shelly"), Some(json!(false)), "no source yet");
    assert_eq!(modules[0]["origin"], "builtin", "shipped with Breezone");
    assert!(modules[0]["manifest"]["requires"]["api"].is_string());

    // The drivers' forms come from the manifests.
    let (_, drivers) = server.call("GET", "/api/drivers", t, None).await;
    let shelly = drivers.as_array().unwrap().iter().find(|d| d["id"] == "shelly").unwrap();
    assert_eq!(shelly["provides"], json!(["energy.power@1", "energy.meter@1", "switch.relay@1", "light@1", "cover.position@1", "climate.heater@1"]));
    assert_eq!(shelly["config"][0]["name"], "host");

    // A source that runs loads its module; switched off, it no longer does.
    let port = fake_shelly(Arc::new(Mutex::new(false))).await;
    let (code, s) = server.call("POST", "/api/sources", t, Some(json!({"driver": "shelly", "name": "Tableau", "config": {"host": format!("127.0.0.1:{port}")}}))).await;
    assert_eq!(code, StatusCode::CREATED, "{s}");
    let (_, modules) = server.call("GET", "/api/modules", t, None).await;
    assert_eq!(loaded(&modules, "shelly"), Some(json!(true)));
    let id = s["id"].as_i64().unwrap();
    let (code, _) = server
        .call("PUT", &format!("/api/sources/{id}"), t, Some(json!({"driver": "shelly", "name": "Tableau", "config": {"host": format!("127.0.0.1:{port}")}, "enabled": false})))
        .await;
    assert_eq!(code, StatusCode::OK);
    let (_, modules) = server.call("GET", "/api/modules", t, None).await;
    assert_eq!(loaded(&modules, "shelly"), Some(json!(false)));

    // Announced with their own version, and what they give.
    let (_, caps) = server.call("GET", "/api/capabilities", t, None).await;
    let announced = caps["modules"].as_array().unwrap().iter().find(|m| m["id"] == "rte").unwrap().clone();
    assert_eq!(announced["provides"], json!(["tariff.day_color@1", "conditions@1"]));
    assert!(caps["host"]["traits"]["cover.position"]["1"].is_number());

    // Paired by steps: a module added with its form has none, an unknown step is refused.
    let (code, _) = server.call("POST", "/api/modules/shelly/pairing", t, Some(json!({"step": "link", "input": {}}))).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, _) = server.call("POST", "/api/modules/hue/pairing", t, Some(json!({"step": "dance", "input": {"host": "127.0.0.1"}}))).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, _) = server.call("POST", "/api/modules/nothing/pairing", t, Some(json!({"step": "link"}))).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}
