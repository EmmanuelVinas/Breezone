//! The forecast of OpenWeather (OpenWeatherMap), worldwide, with the API key of a free account
//! (`weather.forecast@1`). As Home Assistant's `openweathermap` integration (pyopenweathermap),
//! which reads One Call 3.0 or, for a key without it, the free 2.5 APIs:
//!
//!   GET https://api.openweathermap.org/data/3.0/onecall?lat&lon&units=metric&appid  (current, hourly, daily)
//!   GET https://api.openweathermap.org/data/2.5/weather?lat&lon&units=metric&appid   (current)
//!   GET https://api.openweathermap.org/data/2.5/forecast?lat&lon&units=metric&appid  (5 days, by 3 hours)
//!
//! One Call needs a subscription of its own (free up to 1,000 calls a day, but with a card): a key
//! it refuses falls back on the 2.5 APIs, whose 3-hour steps are spread over the hours. The
//! condition ids of OpenWeather become the WMO codes of the contract; the days are those of the
//! place (OpenWeather gives its offset from UTC).

use breezone_module_sdk::{host, json, module, Error, Map, Result, Service, Value};
use std::cell::RefCell;

const BASE: &str = "https://api.openweathermap.org";

/// The two queries of a reading share one answer; OpenWeather updates its models every 10 minutes.
const KEEP_S: i64 = 600;

/// One Call refused the key: it is asked again a day later (the subscription may have been taken).
const ONE_CALL_AGAIN_S: i64 = 86_400;

/// Somewhere to check a key, never the home's place.
const CHECK_AT: (f64, f64) = (48.8566, 2.3522);

/// What OpenWeather gave for a place.
#[derive(Clone)]
pub enum Forecast {
    OneCall(Value),
    /// The free APIs: the weather now and the 3-hour steps.
    Free {
        current: Value,
        steps: Value,
    },
}

thread_local! {
    /// The last answer: its place, when, and what it was.
    static LAST: RefCell<Option<(String, i64, Forecast)>> = const { RefCell::new(None) };
    /// The key One Call refused, and when.
    static NO_ONE_CALL: RefCell<Option<(String, i64)>> = const { RefCell::new(None) };
}

fn number(params: &Value, key: &str, limit: f64) -> Result<f64> {
    params[key].as_f64().filter(|v| v.abs() <= limit).ok_or_else(|| Error::Invalid(format!("`{key}`: a number expected")))
}

fn api_key() -> Result<String> {
    let account = host::account("openweathermap")?;
    let key = account["api_key"].as_str().map(str::trim).unwrap_or_default();
    if key.is_empty() {
        return Err(Error::Invalid("la clé d'API OpenWeather est requise".into()));
    }
    Ok(key.to_string())
}

fn refused() -> Error {
    Error::Invalid("OpenWeather refuse la clé d'API : vérifiez-la (une clé neuve peut mettre jusqu'à deux heures à s'activer)".into())
}

/// An API of OpenWeather at a place; `Ok(None)` when it refuses the key (401). The key is never in
/// an error.
fn get(path: &str, lat: f64, lon: f64, key: &str) -> Result<Option<Value>> {
    let url = format!("{BASE}{path}?lat={lat:.4}&lon={lon:.4}&units=metric&appid={key}");
    let a = host::request("GET", &url, &[("Accept", "application/json")], None, 10_000).map_err(|_| Error::Unreachable("OpenWeather ne répond pas".into()))?;
    match a.status {
        200..=299 => a.json().map(Some),
        401 => Ok(None),
        429 => Err(Error::Unreachable("OpenWeather : trop de demandes pour cette clé aujourd'hui".into())),
        s => Err(Error::Unreachable(format!("OpenWeather : HTTP {s}"))),
    }
}

/// The forecast at a place, kept for the second query of a reading.
fn forecast(params: &Value) -> Result<Forecast> {
    let (lat, lon) = (number(params, "lat", 90.0)?, number(params, "lon", 180.0)?);
    let place = format!("{lat:.4},{lon:.4}");
    let now = host::now();
    if let Some(kept) = LAST.with(|l| l.borrow().as_ref().filter(|(p, at, _)| *p == place && now - at < KEEP_S).map(|(_, _, f)| f.clone())) {
        return Ok(kept);
    }
    let key = api_key()?;
    let one_call = !NO_ONE_CALL.with(|n| n.borrow().as_ref().is_some_and(|(k, at)| *k == key && now - at < ONE_CALL_AGAIN_S));
    let mut got = None;
    if one_call {
        match get("/data/3.0/onecall", lat, lon, &key)? {
            Some(v) => got = Some(Forecast::OneCall(v)),
            None => NO_ONE_CALL.with(|n| *n.borrow_mut() = Some((key.clone(), now))),
        }
    }
    let got = match got {
        Some(f) => f,
        None => {
            let current = get("/data/2.5/weather", lat, lon, &key)?.ok_or_else(refused)?;
            let steps = get("/data/2.5/forecast", lat, lon, &key)?.ok_or_else(refused)?;
            Forecast::Free { current, steps }
        }
    };
    LAST.with(|l| *l.borrow_mut() = Some((place, now, got.clone())));
    Ok(got)
}

/// The WMO code (as Open-Meteo gives) of an OpenWeather condition id: 502 (heavy rain) → 65.
pub fn wmo(id: i64) -> Option<i64> {
    Some(match id {
        200..=232 => 95,
        300 | 310 => 51,
        301 | 311 | 313 | 321 => 53,
        302 | 312 | 314 => 55,
        500 => 61,
        501 => 63,
        502..=504 => 65,
        511 | 611 | 612 | 615 => 66,
        613 | 616 => 67,
        520 => 80,
        521 => 81,
        522 | 531 => 82,
        600 => 71,
        601 => 73,
        602 => 75,
        620 | 621 => 85,
        622 => 86,
        701..=762 => 45,
        800 => 0,
        801 => 1,
        802 => 2,
        803 | 804 => 3,
        _ => return None,
    })
}

fn code_of(v: &Value) -> Option<i64> {
    v["weather"][0]["id"].as_i64().and_then(wmo)
}

/// m/s → km/h, to a tenth.
fn kmh(v: Option<f64>) -> Option<f64> {
    v.map(|v| (v * 36.0).round() / 10.0)
}

/// The day at the place of a time, given its offset from UTC (seconds).
fn local_day(ts: i64, offset: i64) -> i64 {
    (ts + offset).div_euclid(86_400)
}

fn credited(out: &mut Map<String, Value>) {
    // OpenWeather's data is under CC BY-SA 4.0: credited under the forecast.
    out.insert("credit".into(), json!("OpenWeather"));
    out.insert("credit_url".into(), json!("https://openweathermap.org/"));
}

fn put(out: &mut Map<String, Value>, name: &str, value: Option<impl Into<Value>>) {
    if let Some(v) = value {
        out.insert(name.into(), v.into());
    }
}

/// The rain and snow of the last hour (OpenWeather leaves them out when there is none).
fn last_hour(v: &Value) -> f64 {
    v["rain"]["1h"].as_f64().unwrap_or(0.0) + v["snow"]["1h"].as_f64().unwrap_or(0.0)
}

/// Weather now, today and tomorrow.
pub fn now_of(f: &Forecast, now: i64) -> Value {
    let mut out = Map::new();
    credited(&mut out);
    match f {
        Forecast::OneCall(data) => {
            let c = &data["current"];
            if c.is_object() {
                put(&mut out, "temperature", c["temp"].as_f64());
                put(&mut out, "apparent", c["feels_like"].as_f64());
                put(&mut out, "humidity", c["humidity"].as_f64());
                put(&mut out, "wind", kmh(c["wind_speed"].as_f64()));
                put(&mut out, "precipitation", Some(last_hour(c)));
                put(&mut out, "code", code_of(c));
            }
            let offset = data["timezone_offset"].as_i64().unwrap_or(0);
            let today = local_day(now, offset);
            let days = data["daily"].as_array().map(Vec::as_slice).unwrap_or_default();
            let day = |n: i64| days.iter().find(|d| d["dt"].as_i64().is_some_and(|t| local_day(t, offset) == today + n));
            if let Some(d) = day(0) {
                put(&mut out, "today_min", d["temp"]["min"].as_f64());
                put(&mut out, "today_max", d["temp"]["max"].as_f64());
            }
            if let Some(d) = day(1) {
                put(&mut out, "tomorrow_min", d["temp"]["min"].as_f64());
                put(&mut out, "tomorrow_max", d["temp"]["max"].as_f64());
                put(&mut out, "tomorrow_code", code_of(d));
            }
        }
        Forecast::Free { current: c, steps } => {
            put(&mut out, "temperature", c["main"]["temp"].as_f64());
            put(&mut out, "apparent", c["main"]["feels_like"].as_f64());
            put(&mut out, "humidity", c["main"]["humidity"].as_f64());
            put(&mut out, "wind", kmh(c["wind"]["speed"].as_f64()));
            if c["main"].is_object() {
                put(&mut out, "precipitation", Some(last_hour(c)));
            }
            put(&mut out, "code", code_of(c));
            let offset = c["timezone"].as_i64().or_else(|| steps["city"]["timezone"].as_i64()).unwrap_or(0);
            let today = local_day(now, offset);
            let list = steps["list"].as_array().map(Vec::as_slice).unwrap_or_default();
            let on = |day: i64| list.iter().filter(move |s| s["dt"].as_i64().is_some_and(|t| local_day(t, offset) == day));
            let range =
                |temps: Vec<f64>| (!temps.is_empty()).then(|| (temps.iter().cloned().fold(f64::INFINITY, f64::min), temps.iter().cloned().fold(f64::NEG_INFINITY, f64::max)));
            // Today: what is left of it, and now.
            let mut temps: Vec<f64> = on(today).filter_map(|s| s["main"]["temp"].as_f64()).collect();
            temps.extend(c["main"]["temp"].as_f64());
            if let Some((min, max)) = range(temps) {
                put(&mut out, "today_min", Some(min));
                put(&mut out, "today_max", Some(max));
            }
            if let Some((min, max)) = range(on(today + 1).filter_map(|s| s["main"]["temp"].as_f64()).collect()) {
                put(&mut out, "tomorrow_min", Some(min));
                put(&mut out, "tomorrow_max", Some(max));
            }
            // Tomorrow's weather: the step nearest its middle of the day.
            let noon = (today + 1) * 86_400 + 12 * 3600 - offset;
            put(&mut out, "tomorrow_code", on(today + 1).min_by_key(|s| (s["dt"].as_i64().unwrap_or(0) - noon).abs()).and_then(code_of));
        }
    }
    Value::Object(out)
}

fn hour(ts: i64, temperature: Option<f64>, code: Option<i64>, pop: Option<f64>) -> Value {
    let mut h = Map::new();
    h.insert("ts".into(), json!(ts));
    put(&mut h, "temperature", temperature);
    put(&mut h, "code", code);
    // A probability (0..1) → %.
    put(&mut h, "precipitation_probability", pop.map(|p| (p * 100.0).round()));
    Value::Object(h)
}

/// A time of the free APIs: its temperature, WMO code and chance of rain (0..1).
type Point = (i64, Option<f64>, Option<i64>, Option<f64>);

/// The hour under way and the next 24 hours.
pub fn hours_of(f: &Forecast, now: i64) -> Value {
    match f {
        Forecast::OneCall(data) => Value::Array(
            data["hourly"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|h| Some((h["dt"].as_i64()?, h)))
                .filter(|(ts, _)| ts + 3600 > now && *ts < now + 24 * 3600)
                .map(|(ts, h)| hour(ts, h["temp"].as_f64(), code_of(h), h["pop"].as_f64()))
                .collect(),
        ),
        Forecast::Free { current, steps } => {
            // The weather now then the 3-hour steps; each hour between two gets their temperature
            // in proportion, and the weather of the nearer one.
            let mut points: Vec<Point> = vec![];
            if let Some(ts) = current["dt"].as_i64() {
                points.push((ts, current["main"]["temp"].as_f64(), code_of(current), None));
            }
            for s in steps["list"].as_array().into_iter().flatten() {
                if let Some(ts) = s["dt"].as_i64() {
                    points.push((ts, s["main"]["temp"].as_f64(), code_of(s), s["pop"].as_f64()));
                }
            }
            points.sort_by_key(|p| p.0);
            if points.is_empty() {
                return json!([]);
            }
            let first = now - now.rem_euclid(3600);
            let steps_only: Vec<_> = points.iter().filter(|p| p.3.is_some()).collect();
            Value::Array(
                (0..=24)
                    .map(|i| {
                        let ts = first + i * 3600;
                        let after = points.iter().position(|p| p.0 >= ts);
                        let temperature = match after {
                            Some(0) => points[0].1,
                            None => points[points.len() - 1].1,
                            Some(j) => {
                                let (a, b) = (&points[j - 1], &points[j]);
                                match (a.1, b.1) {
                                    (Some(ta), Some(tb)) => Some(((ta + (tb - ta) * (ts - a.0) as f64 / (b.0 - a.0) as f64) * 10.0).round() / 10.0),
                                    (t, None) | (None, t) => t,
                                }
                            }
                        };
                        let near = points.iter().min_by_key(|p| (p.0 - ts).abs()).and_then(|p| p.2);
                        let pop = steps_only.iter().min_by_key(|p| (p.0 - ts).abs()).and_then(|p| p.3);
                        hour(ts, temperature, near, pop)
                    })
                    .collect(),
            )
        }
    }
}

pub struct OpenWeatherMap;

impl Service for OpenWeatherMap {
    /// The key must open the free APIs (One Call is not needed).
    fn check() -> Result<()> {
        get("/data/2.5/weather", CHECK_AT.0, CHECK_AT.1, &api_key()?)?.ok_or_else(refused).map(|_| ())
    }

    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("weather.forecast@1", "now") => Ok(now_of(&forecast(&params)?, host::now())),
            ("weather.forecast@1", "hours") => Ok(hours_of(&forecast(&params)?, host::now())),
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(service: OpenWeatherMap);

#[cfg(test)]
mod tests;
