//! What Enedis measured on the Linky meter, without any hardware (`energy.history@1`): through
//! Conso API (conso.boris.sh), which holds the Enedis agreement. One gives it the consent of one's
//! meter on its site and gets a personal token; the module's account is that token and the meter
//! number (PRM).
//!
//! Since November 2026 Conso API speaks Enedis « Mesure synchrone V2 » (the former routes answer
//! 404):
//!
//!   GET {conso}/api/consommation_quotidienne?pointId&dateDebut&dateFin       (dateFin excluded)
//!   GET {conso}/api/production_quotidienne?pointId&dateDebut&dateFin
//!   GET {conso}/api/courbe_de_charge_consommation?pointId&dateDebut&dateFin
//!       → {grandeur: [{unite: "Wh" | "W", points: [{v: "6261" | null, d: "2026-05-01"}]}]}
//!       (on a curve, `d` is the END of its interval, in French time: "2026-05-01 00:30:00", and
//!       `p` its length: "PT30M", or "PT10M" or "PT15M" on some meters)

use breezone_module_sdk::{host, json, module, Error, Map, Result, Service, Value};
use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, Weekday};
use std::collections::BTreeMap;

const CONSO: &str = "https://conso.boris.sh";
const HALF_HOUR: i64 = 1800;

/// The meter number: 14 digits.
fn valid_prm(prm: &str) -> bool {
    prm.len() == 14 && prm.chars().all(|c| c.is_ascii_digit())
}

fn account() -> Result<(String, String)> {
    let a = host::account("linky")?;
    let token = a["token"].as_str().map(str::trim).unwrap_or_default().to_string();
    let prm = a["prm"].as_str().unwrap_or_default().replace(' ', "");
    if token.is_empty() || !valid_prm(&prm) {
        return Err(Error::Invalid("le jeton Conso API et le numéro du compteur (PRM, 14 chiffres) sont requis".into()));
    }
    Ok((token, prm))
}

fn readings(what: &str, from: NaiveDate, until: NaiveDate) -> Result<Vec<Point>> {
    let (token, prm) = account()?;
    let url = format!("{CONSO}/api/{what}?pointId={prm}&dateDebut={from}&dateFin={until}");
    let headers = [("Authorization", format!("Bearer {token}")), ("User-Agent", "Breezone (self-hosted home hub)".to_string())];
    let headers: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let a = host::request("GET", &url, &headers, None, 20_000)?;
    if !(200..300).contains(&a.status) {
        let detail: String = String::from_utf8_lossy(&a.body).chars().take(160).collect();
        return Err(if a.status == 401 || a.status == 403 {
            Error::Invalid(format!("Conso API refuse les identifiants ({detail})"))
        } else {
            Error::Unreachable(format!("Conso API répond {} : {detail}", a.status))
        });
    }
    Ok(points(&a.json()?))
}

/// A point of an answer: its date, its value, its interval ("PT30M"; empty when not told).
struct Point {
    date: String,
    value: f64,
    interval: String,
}

/// The points of a « Mesure synchrone V2 » answer, the missing ones left out.
fn points(answer: &Value) -> Vec<Point> {
    answer["grandeur"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|g| g["points"].as_array().cloned().unwrap_or_default())
        .filter_map(|p| {
            let value = p["v"].as_str().and_then(|v| v.trim().parse().ok()).or_else(|| p["v"].as_f64())?;
            Some(Point { date: p["d"].as_str()?.to_string(), value, interval: p["p"].as_str().unwrap_or_default().to_string() })
        })
        .collect()
}

fn last_sunday(year: i32, month: u32) -> NaiveDate {
    let mut d = NaiveDate::from_ymd_opt(year, month, 31).unwrap_or_default();
    while d.weekday() != Weekday::Sun {
        d = d.pred_opt().unwrap_or(d);
    }
    d
}

/// A time in France as a timestamp: summer time from 2:00 on the last Sunday of March to 3:00 on
/// the last Sunday of October (the hour told twice is taken the first time).
pub fn paris(local: NaiveDateTime) -> i64 {
    let y = local.year();
    let start = last_sunday(y, 3).and_hms_opt(2, 0, 0).unwrap_or_default();
    let end = last_sunday(y, 10).and_hms_opt(3, 0, 0).unwrap_or_default();
    let offset = if local >= start && local < end { 2 } else { 1 };
    local.and_utc().timestamp() - offset * 3600
}

/// The seconds of an interval ("PT10M", "PT1H"); a half hour when it is not told.
fn seconds(interval: &str) -> i64 {
    let of = |unit: char, s: i64| Some(interval.strip_prefix("PT")?.strip_suffix(unit)?.parse::<i64>().ok()? * s);
    of('M', 60).or_else(|| of('H', 3600)).filter(|s| (60..=3600).contains(s)).unwrap_or(HALF_HOUR)
}

/// The half hours the interval ending at `date` ("2026-11-17 00:30:00", French time) is in.
fn half_hours(date: &str, interval: &str) -> Option<Vec<i64>> {
    let end = paris(NaiveDateTime::parse_from_str(date, "%Y-%m-%d %H:%M:%S").ok()?);
    let start = end - seconds(interval);
    Some((start.div_euclid(HALF_HOUR)..=(end - 1).div_euclid(HALF_HOUR)).map(|h| h * HALF_HOUR).collect())
}

fn day(params: &Value, key: &str) -> Result<NaiveDate> {
    params[key].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).ok_or_else(|| Error::Invalid(format!("`{key}`: YYYY-MM-DD expected")))
}

/// The energy of each day from `from` to `until` (included), in kWh.
fn days(from: NaiveDate, until: NaiveDate) -> Result<Value> {
    // Conso API's end is excluded.
    let end = until + Days::new(1);
    let mut out: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for Point { date, value: wh, .. } in readings("consommation_quotidienne", from, end)? {
        out.entry(date.clone()).or_default().insert("consumption".into(), json!(wh / 1000.0));
    }
    // Only there when the meter produces.
    if let Ok(made) = readings("production_quotidienne", from, end) {
        for Point { date, value: wh, .. } in made {
            out.entry(date).or_default().insert("production".into(), json!(wh / 1000.0));
        }
    }
    Ok(Value::Array(
        out.into_iter()
            .map(|(d, mut m)| {
                m.insert("day".into(), json!(d.get(..10).unwrap_or(&d)));
                Value::Object(m)
            })
            .collect(),
    ))
}

/// The mean power of each half hour of a day, whatever the interval of the meter.
fn curve(day: NaiveDate) -> Result<Value> {
    let list = readings("courbe_de_charge_consommation", day, day + Days::new(1))?;
    let mut sums: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
    for p in &list {
        for half in half_hours(&p.date, &p.interval).unwrap_or_default() {
            let s = sums.entry(half).or_default();
            *s = (s.0 + p.value, s.1 + 1.0);
        }
    }
    Ok(Value::Array(sums.into_iter().map(|(ts, (sum, n))| json!({"ts": ts, "power": sum / n})).collect()))
}

pub struct Linky;

impl Service for Linky {
    /// The meter must answer with its last days; its number is kept as Enedis writes it (14
    /// digits, without the spaces typed).
    fn check() -> Result<()> {
        let today = chrono::DateTime::from_timestamp(host::now(), 0).map(|t| t.date_naive()).unwrap_or_default();
        readings("consommation_quotidienne", today - Days::new(7), today)?;
        let (_, prm) = account()?;
        host::account_update(&json!({ "prm": prm }))
    }

    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("energy.history@1", "days") => days(day(&params, "from")?, day(&params, "until")?),
            ("energy.history@1", "curve") => curve(day(&params, "day")?),
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(service: Linky);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    #[test]
    fn french_time() {
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap();
        assert_eq!(paris(at("2026-11-17 01:00:00")), at("2026-11-17 00:00:00").and_utc().timestamp());
        assert_eq!(paris(at("2026-07-01 02:00:00")), at("2026-07-01 00:00:00").and_utc().timestamp());
        let midnight = at("2026-11-16 23:00:00").and_utc().timestamp();
        assert_eq!(half_hours("2026-11-17 00:30:00", "PT30M"), Some(vec![midnight]));
        assert_eq!(half_hours("2026-11-17 00:30:00", ""), Some(vec![midnight]));
        assert_eq!(half_hours("2026-11-17 00:10:00", "PT10M"), Some(vec![midnight]));
        assert_eq!(half_hours("2026-11-17 01:00:00", "PT60M"), Some(vec![midnight, midnight + 1800]));
    }

    #[test]
    fn days_and_half_hours() {
        testing::reset();
        testing::account("linky", &json!({"token": "t", "prm": "12345678901234"}));
        let answer = |unite: &str, points: Value| json!({"idPrm": "12345678901234", "pas": "P1D", "grandeur": [{"grandeurMetier": "CONS", "grandeurPhysique": "EA", "unite": unite, "points": points, "calendrier": []}], "contexte": []});
        testing::answer_json(
            "GET",
            "/api/consommation_quotidienne",
            &answer("Wh", json!([{"v": "8450", "d": "2026-11-20"}, {"v": "9100", "d": "2026-11-21"}, {"v": null, "d": "2026-11-22"}])),
        );
        testing::answer_json("GET", "/api/production_quotidienne", &answer("Wh", json!([{"v": "1200", "d": "2026-11-21"}])));
        testing::answer_json("GET", "/api/courbe_de_charge_consommation", &answer("W", json!([{"v": "640", "d": "2026-11-21 00:30:00", "p": "PT30M", "n": "B"}])));
        let d = Linky::query("energy.history@1", "days", json!({"from": "2026-11-20", "until": "2026-11-21"})).unwrap();
        assert_eq!(d, json!([{"day": "2026-11-20", "consumption": 8.45}, {"day": "2026-11-21", "consumption": 9.1, "production": 1.2}]));
        assert!(testing::requests()[0].ends_with("/api/consommation_quotidienne?pointId=12345678901234&dateDebut=2026-11-20&dateFin=2026-11-22"), "{:?}", testing::requests());
        let c = Linky::query("energy.history@1", "curve", json!({"day": "2026-11-21"})).unwrap();
        assert_eq!(c[0]["power"], json!(640.0));
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap().and_utc().timestamp();
        assert_eq!(c[0]["ts"], json!(at("2026-11-20 23:00:00")), "the half hour from midnight, French time");
        let ten = |d: &str, v: &str| json!({"v": v, "d": format!("2026-11-22 {d}:00"), "p": "PT10M", "n": "B"});
        testing::answer_json(
            "GET",
            "/api/courbe_de_charge_consommation",
            &answer("W", json!([ten("00:10", "600"), ten("00:20", "900"), ten("00:30", "1200"), ten("00:40", "300")])),
        );
        let c = Linky::query("energy.history@1", "curve", json!({"day": "2026-11-22"})).unwrap();
        let first = at("2026-11-21 23:00:00");
        assert_eq!(c, json!([{"ts": first, "power": 900.0}, {"ts": first + 1800, "power": 300.0}]), "a meter read every 10 minutes");
        assert!(Linky::check().is_ok());
        testing::account("linky", &json!({"token": "t", "prm": "123"}));
        assert!(matches!(Linky::check(), Err(Error::Invalid(_))));
    }
}
