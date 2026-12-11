//! Ecowitt weather station gateways and consoles (GW1100, GW1200, GW2000, GW3000, WN1980,
//! HP2560…) and the sensors they receive, on the local network: their HTTP API, as Cumulus MX and
//! openHAB read it (Home Assistant waits for the gateway to push to it instead).
//!
//!   GET /get_version       → {"version": "Version: GW1100A_V2.3.4"}
//!   GET /get_network_info  → {"mac": "E8:DB:84:0F:15:43", …}
//!   GET /get_livedata_info → {"common_list": [{"id": "0x02", "val": "23.5", "unit": "C"}…],
//!                             "rain": […], "wh25": [{intemp, inhumi, rel…}], "ch_aisle": [{channel, temp, humidity}],
//!                             "ch_temp", "ch_soil", "ch_pm25", "ch_leak", "ch_leaf", "co2", "lightning"}
//!
//! Every value comes as text, in the units chosen on the gateway, the unit in the value
//! ("9.00 km/h") or beside it: all are turned into °C, hPa, km/h and mm.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5000;

/// Model, firmware and MAC address of the gateway.
type Known = (String, Option<String>, Option<String>);

pub struct Ecowitt {
    host: String,
    mac: Option<String>,
    known: RefCell<Option<Known>>,
}

/// A value as a number in the unit Breezone shows: `("73.4", "F")` → 23.0.
pub fn metric(val: &str, unit: Option<&str>) -> Option<(f64, &'static str)> {
    let val = val.trim();
    let split = val.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+')).unwrap_or(val.len());
    let n: f64 = val[..split].trim().parse().ok().filter(|n: &f64| n.is_finite())?;
    let unit = unit.map(str::trim).filter(|u| !u.is_empty()).unwrap_or(val[split..].trim()).to_lowercase();
    let round = |x: f64, d: i32| (x * 10f64.powi(d)).round() / 10f64.powi(d);
    Some(match unit.trim_start_matches('°') {
        "c" => (round(n, 1), "°C"),
        "f" => (round((n - 32.0) * 5.0 / 9.0, 1), "°C"),
        "hpa" => (round(n, 1), "hPa"),
        "inhg" => (round(n * 33.8639, 1), "hPa"),
        "mmhg" => (round(n * 1.33322, 1), "hPa"),
        "km/h" => (round(n, 1), "km/h"),
        "m/s" => (round(n * 3.6, 1), "km/h"),
        "mph" => (round(n * 1.609_344, 1), "km/h"),
        "knots" | "kn" => (round(n * 1.852, 1), "km/h"),
        "ft/s" => (round(n * 1.097_28, 1), "km/h"),
        "mm" => (round(n, 1), "mm"),
        "in" => (round(n * 25.4, 1), "mm"),
        "mm/hr" | "mm/h" => (round(n, 1), "mm/h"),
        "in/hr" | "in/h" => (round(n * 25.4, 1), "mm/h"),
        "%" => (round(n, 0), "%"),
        "w/m2" | "w/m²" => (round(n, 1), "W/m²"),
        "klux" => (round(n * 1000.0, 0), "lx"),
        "lux" => (round(n, 0), "lx"),
        "km" => (round(n, 0), "km"),
        "mi" => (round(n * 1.609_344, 0), "km"),
        "" => (n, ""),
        _ => (n, ""),
    })
}

/// The battery of the sensors that tell a level from 0 to 5, in %.
fn level(v: &Value) -> Option<f64> {
    v.as_str().and_then(|s| s.parse::<f64>().ok()).filter(|l| (0.0..=5.0).contains(l)).map(|l| l * 20.0)
}

/// What each line of `common_list` is: (reference, name, its place in the state).
const COMMON: &[(&str, &str, &str)] = &[
    ("0x02", "outdoor", "temperature"),
    ("0x07", "outdoor", "humidity"),
    ("0x09", "outdoor", "pressure"),
    ("0x01", "indoor", "temperature"),
    ("0x06", "indoor", "humidity"),
    ("0x03", "dew_point", "value"),
    ("3", "feels_like", "value"),
    ("0x0B", "wind", "value"),
    ("0x0C", "gust", "value"),
    ("0x0A", "wind_direction", "value"),
    ("0x15", "solar", "value"),
    ("0x17", "uv", "value"),
];

const RAIN: &[(&str, &str)] = &[("0x0E", "rain_rate"), ("0x10", "rain_day"), ("0x0D", "rain_event")];

fn name(reference: &str) -> String {
    let fixed = match reference {
        "outdoor" => "extérieur",
        "indoor" => "intérieur",
        "dew_point" => "point de rosée",
        "feels_like" => "ressenti",
        "wind" => "vent",
        "gust" => "rafales",
        "wind_direction" => "direction du vent",
        "solar" => "rayonnement solaire",
        "uv" => "indice UV",
        "rain_rate" => "pluie (intensité)",
        "rain_day" => "pluie du jour",
        "rain_event" => "pluie de l'épisode",
        "co2" => "qualité de l'air",
        "co2_pm25" => "particules fines",
        "lightning" => "distance de la foudre",
        "lightning_count" => "éclairs du jour",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_string();
    }
    let (kind, n) = reference.rsplit_once('_').unwrap_or((reference, ""));
    match kind {
        "aisle" | "temp" => format!("capteur {n}"),
        "soil" => format!("humidité du sol {n}"),
        "pm25" => format!("particules fines {n}"),
        "leak" => format!("fuite {n}"),
        "leaf" => format!("humidité des feuilles {n}"),
        _ => reference.to_string(),
    }
}

/// One thing the gateway reads: reference, kind, trait, its name when the user gave one, state.
struct Reading {
    reference: String,
    kind: &'static str,
    trait_: &'static str,
    label: Option<String>,
    state: State,
}

/// All the gateway reads, from `/get_livedata_info`.
pub fn readings(v: &Value) -> Vec<(String, &'static str, &'static str, Option<String>, State)> {
    let mut out: Vec<Reading> = vec![];
    fn add(out: &mut Vec<Reading>, reference: &str, kind: &'static str, trait_: &'static str, label: Option<String>, key: &str, value: Value) {
        if let Some(r) = out.iter_mut().find(|r| r.reference == reference) {
            r.state.insert(key.into(), value);
        } else {
            let mut state = State::new();
            state.insert(key.into(), value);
            out.push(Reading { reference: reference.into(), kind, trait_, label, state });
        }
    }
    macro_rules! put {
        ($($a:expr),*) => { add(&mut out, $($a),*) };
    }
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let text = |o: &Value, k: &str| o[k].as_str().map(str::to_string);
    let label = |o: &Value| o["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);

    for item in list("common_list") {
        let (Some(id), Some(val)) = (item["id"].as_str(), item["val"].as_str()) else { continue };
        let Some((reference, field)) = COMMON.iter().find(|(i, ..)| i.eq_ignore_ascii_case(id)).map(|(_, r, f)| (*r, *f)) else { continue };
        let Some((n, unit)) = metric(val, item["unit"].as_str()) else { continue };
        if field == "value" {
            put!(reference, "sensor", "generic.sensor@1", None, "value", json!(n));
            put!(
                reference,
                "sensor",
                "generic.sensor@1",
                None,
                "unit",
                json!(match reference {
                    "wind_direction" => "°",
                    "uv" => "",
                    _ => unit,
                })
            );
        } else {
            put!(reference, "sensor", "environment.sensor@1", None, field, json!(n));
        }
    }
    // A piezo rain gauge is read before a tipping one: it is the one the gateway shows.
    for group in ["piezoRain", "rain"] {
        for item in list(group) {
            let (Some(id), Some(val)) = (item["id"].as_str(), item["val"].as_str()) else { continue };
            let Some(reference) = RAIN.iter().find(|(i, _)| i.eq_ignore_ascii_case(id)).map(|(_, r)| *r) else { continue };
            if out.iter().any(|r| r.reference == reference) {
                continue;
            }
            if let Some((n, unit)) = metric(val, item["unit"].as_str()) {
                put!(reference, "sensor", "generic.sensor@1", None, "value", json!(n));
                put!(reference, "sensor", "generic.sensor@1", None, "unit", json!(unit));
            }
        }
    }
    for w in list("wh25") {
        let unit = w["unit"].as_str();
        if let Some((t, _)) = text(&w, "intemp").and_then(|t| metric(&t, unit)) {
            put!("indoor", "sensor", "environment.sensor@1", None, "temperature", json!(t));
        }
        if let Some((h, _)) = text(&w, "inhumi").and_then(|h| metric(&h, None)) {
            put!("indoor", "sensor", "environment.sensor@1", None, "humidity", json!(h));
        }
        if let Some((p, _)) = text(&w, "rel").and_then(|p| metric(&p, None)) {
            put!("indoor", "sensor", "environment.sensor@1", None, "pressure", json!(p));
        }
    }
    for (group, prefix) in [("ch_aisle", "aisle"), ("ch_temp", "temp")] {
        for c in list(group) {
            let Some(ch) = text(&c, "channel") else { continue };
            let reference = format!("{prefix}_{ch}");
            if let Some((t, _)) = text(&c, "temp").and_then(|t| metric(&t, c["unit"].as_str())) {
                put!(&reference, "sensor", "environment.sensor@1", label(&c), "temperature", json!(t));
            }
            if let Some((h, _)) = text(&c, "humidity").and_then(|h| metric(&h, None)) {
                put!(&reference, "sensor", "environment.sensor@1", label(&c), "humidity", json!(h));
            }
        }
    }
    for (group, prefix, key) in [("ch_soil", "soil", "humidity"), ("ch_leaf", "leaf", "humidity"), ("ch_pm25", "pm25", "PM25")] {
        for c in list(group) {
            let (Some(ch), Some(val)) = (text(&c, "channel"), text(&c, key)) else { continue };
            let reference = format!("{prefix}_{ch}");
            let Some((n, unit)) = metric(&val, None) else { continue };
            put!(&reference, "sensor", "generic.sensor@1", label(&c), "value", json!(n));
            put!(&reference, "sensor", "generic.sensor@1", label(&c), "unit", json!(if key == "PM25" { "µg/m³" } else { unit }));
        }
    }
    for c in list("ch_leak") {
        let Some(ch) = text(&c, "channel") else { continue };
        let reference = format!("leak_{ch}");
        let leak = c["status"].as_str().is_some_and(|s| !s.eq_ignore_ascii_case("normal"));
        put!(&reference, "sensor", "sensor.leak@1", label(&c), "leak", json!(leak));
        if let Some(b) = level(&c["battery"]) {
            put!(&reference, "sensor", "sensor.leak@1", label(&c), "battery", json!(b));
        }
    }
    for c in list("co2") {
        let unit = c["unit"].as_str();
        if let Some(co2) = text(&c, "CO2").and_then(|v| v.trim().parse::<f64>().ok()) {
            put!("co2", "sensor", "environment.sensor@1", None, "co2", json!(co2));
        }
        if let Some((t, _)) = text(&c, "temp").and_then(|t| metric(&t, unit)) {
            put!("co2", "sensor", "environment.sensor@1", None, "temperature", json!(t));
        }
        if let Some((h, _)) = text(&c, "humidity").and_then(|h| metric(&h, None)) {
            put!("co2", "sensor", "environment.sensor@1", None, "humidity", json!(h));
        }
        if let Some(b) = level(&c["battery"]) {
            put!("co2", "sensor", "environment.sensor@1", None, "battery", json!(b));
        }
        if let Some((pm, _)) = text(&c, "PM25").and_then(|v| metric(&v, None)) {
            put!("co2_pm25", "sensor", "generic.sensor@1", None, "value", json!(pm));
            put!("co2_pm25", "sensor", "generic.sensor@1", None, "unit", json!("µg/m³"));
        }
    }
    for c in list("lightning") {
        // No strike heard yet: no distance.
        if let Some((d, unit)) = text(&c, "distance").and_then(|d| metric(&d, None)).filter(|(d, _)| *d > 0.0) {
            put!("lightning", "sensor", "generic.sensor@1", None, "value", json!(d));
            put!("lightning", "sensor", "generic.sensor@1", None, "unit", json!(unit));
        }
        if let Some(n) = text(&c, "count").and_then(|n| n.trim().parse::<f64>().ok()) {
            put!("lightning_count", "sensor", "generic.sensor@1", None, "value", json!(n));
        }
    }
    out.into_iter().map(|r| (r.reference, r.kind, r.trait_, r.label, r.state)).collect()
}

/// `GW1100A` and `V2.3.4` from `Version: GW1100A_V2.3.4`.
pub fn version(v: &Value) -> Option<(String, String)> {
    let s = v["version"].as_str()?.trim();
    let s = s.split_once(':').map_or(s, |(_, rest)| rest).trim();
    let (model, firmware) = s.rsplit_once('_')?;
    Some((model.to_string(), firmware.to_string()))
}

fn mac(v: &Value) -> Option<String> {
    v["mac"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()).filter(|m| m.len() == 12)
}

impl Ecowitt {
    fn get(&self, path: &str) -> Result<Value> {
        let (status, v) = host::get_json(&format!("http://{}{path}", self.host), TIMEOUT_MS)?;
        if status != 200 {
            return Err(Error::Unreachable(format!("Ecowitt {}: HTTP {status}", self.host)));
        }
        Ok(v)
    }

    /// Model, firmware and MAC address, asked once.
    fn known(&self) -> Result<Known> {
        if let Some(k) = self.known.borrow().clone() {
            return Ok(k);
        }
        let v = self.get("/get_version")?;
        let (model, firmware) = version(&v).ok_or_else(|| Error::Unreachable(format!("{}: not an Ecowitt gateway", self.host)))?;
        let found = self.get("/get_network_info").ok().as_ref().and_then(mac);
        if let (Some(expected), Some(found)) = (&self.mac, &found) {
            if expected != found {
                return Err(Error::Unreachable(format!("{} is now another Ecowitt gateway ({found}): its address changed", self.host)));
            }
        }
        let k = (model, Some(firmware), found);
        *self.known.borrow_mut() = Some(k.clone());
        Ok(k)
    }

    fn live(&self) -> Result<Value> {
        self.get("/get_livedata_info").inspect_err(|_| {
            *self.known.borrow_mut() = None;
        })
    }
}

impl Driver for Ecowitt {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("l'adresse de la passerelle Ecowitt est requise".into()))?;
        let mac = config["device_id"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()).filter(|m| !m.is_empty());
        Ok(Ecowitt { host: host.to_string(), mac, known: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let (model, firmware, mac) = self.known()?;
        let devices: Vec<DeviceInfo> = readings(&self.live()?)
            .into_iter()
            .map(|(reference, kind, trait_, label, _)| {
                let n = label.unwrap_or_else(|| name(&reference));
                device(reference, kind, &[trait_], format!("Ecowitt – {n}"))
            })
            .collect();
        Ok(Described { model: format!("Ecowitt {model}"), firmware, identity: mac.map(|m| format!("ecowitt-{m}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.known()?;
        Ok(readings(&self.live()?).into_iter().map(|(r, .., s)| (r, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let (status, v) = host::get_json(&format!("http://{host_}/get_version"), 2_000).ok()?;
        let (model, firmware) = version(&v).filter(|_| status == 200)?;
        let mac = host::get_json(&format!("http://{host_}/get_network_info"), 2_000).ok().and_then(|(_, n)| mac(&n));
        Some(Found { model: format!("Ecowitt {model}"), device_id: mac.clone(), mac, firmware: Some(firmware), ..Found::default() })
    }

    fn diagnostic(&self) -> Result<Value> {
        let live = self.live()?;
        let groups: Vec<&String> = live.as_object().map(|o| o.keys().collect()).unwrap_or_default();
        Ok(json!({"groups": groups, "common_ids": live["common_list"].as_array().map(|l| l.iter().map(|i| i["id"].clone()).collect::<Vec<_>>())}))
    }
}

module!(Ecowitt);
