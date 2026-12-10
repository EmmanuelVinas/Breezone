//! The forecast of the Norwegian Meteorological Institute (Met.no), worldwide and without an
//! account (`weather.forecast@1`). As Home Assistant's `met` integration (pyMetno): the
//! `complete` location forecast, with a User-Agent that names the application, as Met.no asks.
//!
//!   GET https://api.met.no/weatherapi/locationforecast/2.0/complete?lat&lon
//!
//! Met.no gives UTC times and weather symbols ("lightrain_day"): the symbols become the WMO codes
//! of the contract, and the days are those of the solar time of the place (the module does not
//! know its time zone; at most an hour or two off at the edges of the day).

use breezone_module_sdk::{host, json, module, Error, Map, Result, Service, Value};
use std::cell::RefCell;

/// Met.no asks for its answers to be kept until they expire: the two queries of a reading share one.
const KEEP_S: i64 = 600;

thread_local! {
    static LAST: RefCell<Option<(String, i64, Value)>> = const { RefCell::new(None) };
}

fn number(params: &Value, key: &str, limit: f64) -> Result<f64> {
    params[key].as_f64().filter(|v| v.abs() <= limit).ok_or_else(|| Error::Invalid(format!("`{key}`: a number expected")))
}

/// Met.no's forecast at a place (4 decimals at most, as its terms of service ask).
fn forecast(params: &Value) -> Result<Value> {
    let (lat, lon) = (number(params, "lat", 90.0)?, number(params, "lon", 180.0)?);
    let url = format!("https://api.met.no/weatherapi/locationforecast/2.0/complete?lat={:.4}&lon={:.4}", lat, lon);
    let now = host::now();
    if let Some(kept) = LAST.with(|l| l.borrow().as_ref().filter(|(u, at, _)| *u == url && now - at < KEEP_S).map(|(_, _, v)| v.clone())) {
        return Ok(kept);
    }
    let a = host::request("GET", &url, &[("User-Agent", "Breezone https://breezone.cloud"), ("Accept", "application/json")], None, 10_000)?;
    if !(200..300).contains(&a.status) {
        return Err(Error::Unreachable(format!("Met.no: HTTP {}", a.status)));
    }
    let data: Value = a.json()?;
    LAST.with(|l| *l.borrow_mut() = Some((url, now, data.clone())));
    Ok(data)
}

/// The WMO code (as Open-Meteo gives) of a Met.no symbol: "heavyrainshowers_night" → 82.
pub fn wmo(symbol: &str) -> Option<i64> {
    let s = symbol.split('_').next()?;
    if s.contains("thunder") {
        return Some(95);
    }
    let strength = |light: i64, normal: i64, heavy: i64| {
        if s.starts_with("light") {
            light
        } else if s.starts_with("heavy") {
            heavy
        } else {
            normal
        }
    };
    let showers = s.ends_with("showers");
    Some(match s {
        "clearsky" => 0,
        "fair" => 1,
        "partlycloudy" => 2,
        "cloudy" => 3,
        "fog" => 45,
        _ if s.contains("rain") && showers => strength(80, 81, 82),
        _ if s.contains("rain") => strength(61, 63, 65),
        _ if s.contains("sleet") => strength(66, 66, 67),
        _ if s.contains("snow") && showers => strength(85, 85, 86),
        _ if s.contains("snow") => strength(71, 73, 75),
        _ => return None,
    })
}

/// An entry of the series: its time, what is measured at that time, and the next hour's.
struct Step<'a> {
    ts: i64,
    instant: &'a Value,
    next: &'a Value,
}

fn steps(data: &Value) -> Vec<Step<'_>> {
    data["properties"]["timeseries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let ts = chrono::DateTime::parse_from_rfc3339(e["time"].as_str()?).ok()?.timestamp();
            // Beyond two or three days Met.no only gives 6-hour summaries.
            let next = if e["data"]["next_1_hours"].is_object() { &e["data"]["next_1_hours"] } else { &e["data"]["next_6_hours"] };
            Some(Step { ts, instant: &e["data"]["instant"]["details"], next })
        })
        .collect()
}

/// The day, in solar time at `lon`, of a time.
fn solar_day(ts: i64, lon: f64) -> i64 {
    (ts + (lon / 15.0 * 3600.0).round() as i64).div_euclid(86_400)
}

/// Weather now, today and tomorrow.
pub fn now_of(data: &Value, now: i64, lon: f64) -> Value {
    let list = steps(data);
    let mut out = Map::new();
    // MET Norway's data is under CC BY 4.0: credited under the forecast.
    out.insert("credit".into(), json!("MET Norway"));
    out.insert("credit_url".into(), json!("https://www.met.no/en"));
    // The step under way: the last one started, else the first.
    if let Some(cur) = list.iter().rev().find(|s| s.ts <= now).or(list.first()) {
        let d = cur.instant;
        for (name, value) in [
            ("temperature", d["air_temperature"].as_f64()),
            ("apparent", d["apparent_air_temperature"].as_f64()),
            ("humidity", d["relative_humidity"].as_f64()),
            // m/s → km/h
            ("wind", d["wind_speed"].as_f64().map(|v| (v * 36.0).round() / 10.0)),
            ("precipitation", cur.next["details"]["precipitation_amount"].as_f64()),
        ] {
            if let Some(v) = value {
                out.insert(name.into(), json!(v));
            }
        }
        if let Some(code) = cur.next["summary"]["symbol_code"].as_str().and_then(wmo) {
            out.insert("code".into(), json!(code));
        }
    }
    let today = solar_day(now, lon);
    for (day, min, max) in [(today, "today_min", "today_max"), (today + 1, "tomorrow_min", "tomorrow_max")] {
        let temps: Vec<f64> = list.iter().filter(|s| solar_day(s.ts, lon) == day).filter_map(|s| s.instant["air_temperature"].as_f64()).collect();
        if !temps.is_empty() {
            out.insert(min.into(), json!(temps.iter().cloned().fold(f64::INFINITY, f64::min)));
            out.insert(max.into(), json!(temps.iter().cloned().fold(f64::NEG_INFINITY, f64::max)));
        }
    }
    // Tomorrow's weather: the symbol of its middle of the day.
    let noon = (today + 1) * 86_400 + 12 * 3600 - (lon / 15.0 * 3600.0).round() as i64;
    if let Some(code) =
        list.iter().filter(|s| solar_day(s.ts, lon) == today + 1).min_by_key(|s| (s.ts - noon).abs()).and_then(|s| s.next["summary"]["symbol_code"].as_str()).and_then(wmo)
    {
        out.insert("tomorrow_code".into(), json!(code));
    }
    Value::Object(out)
}

/// The hour under way and the next 24 hours.
pub fn hours_of(data: &Value, now: i64) -> Value {
    Value::Array(
        steps(data)
            .iter()
            .filter(|s| s.ts + 3600 > now && s.ts < now + 24 * 3600)
            .map(|s| {
                let mut h = Map::new();
                h.insert("ts".into(), json!(s.ts));
                if let Some(t) = s.instant["air_temperature"].as_f64() {
                    h.insert("temperature".into(), json!(t));
                }
                if let Some(c) = s.next["summary"]["symbol_code"].as_str().and_then(wmo) {
                    h.insert("code".into(), json!(c));
                }
                // Given in some countries only (the Nordic ones).
                if let Some(p) = s.next["details"]["probability_of_precipitation"].as_f64() {
                    h.insert("precipitation_probability".into(), json!(p));
                }
                Value::Object(h)
            })
            .collect(),
    )
}

pub struct Met;

impl Service for Met {
    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("weather.forecast@1", "now") => {
                let lon = number(&params, "lon", 180.0)?;
                Ok(now_of(&forecast(&params)?, host::now(), lon))
            }
            ("weather.forecast@1", "hours") => Ok(hours_of(&forecast(&params)?, host::now())),
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(service: Met);

#[cfg(test)]
mod tests;
