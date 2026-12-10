//! A Tuya device as Breezone devices: its codes (Tuya's standard instruction set) read with the
//! ranges and scales of its specification.

use breezone_module_sdk::{device, serde_json, DeviceInfo, State, Value};
use serde_json::{json, Map};
use std::collections::BTreeMap;

/// What the specification says of a code: its type and its values (range, scale, unit, enum).
#[derive(Debug, Clone, Default)]
pub struct Spec {
    pub codes: BTreeMap<String, (String, Value)>,
    /// The number of each code's data point, by which the device itself knows it (`dp_id`, given
    /// by version 1.1 of the specification): what the local network speaks.
    pub dps: BTreeMap<String, String>,
}

impl Spec {
    /// From `/v1.1/devices/{id}/specifications` (or 1.0, without the numbers of the data points):
    /// its functions and statuses, whose `values` are JSON in a string.
    pub fn of(v: &Value) -> Self {
        let mut codes = BTreeMap::new();
        let mut dps = BTreeMap::new();
        for list in ["status", "functions"] {
            for c in v[list].as_array().into_iter().flatten() {
                let Some(code) = c["code"].as_str() else { continue };
                if let Some(dp) = c["dp_id"].as_u64().map(|n| n.to_string()).or_else(|| c["dp_id"].as_str().map(str::to_string)) {
                    dps.entry(dp).or_insert_with(|| code.to_string());
                }
                let values = match &c["values"] {
                    Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
                    other => other.clone(),
                };
                codes.entry(code.to_string()).or_insert((c["type"].as_str().unwrap_or_default().to_string(), values));
            }
        }
        Spec { codes, dps }
    }

    /// The data point of a code.
    pub fn dp(&self, code: &str) -> Option<&str> {
        self.dps.iter().find(|(_, c)| *c == code).map(|(dp, _)| dp.as_str())
    }

    fn values(&self, code: &str) -> Option<&Value> {
        self.codes.get(code).map(|(_, v)| v)
    }

    fn number(&self, code: &str, key: &str) -> Option<f64> {
        self.values(code).and_then(|v| v[key].as_f64())
    }

    fn scale(&self, code: &str) -> i32 {
        self.number(code, "scale").unwrap_or(0.0) as i32
    }

    fn max(&self, code: &str, default: f64) -> f64 {
        self.number(code, "max").filter(|m| *m > 0.0).unwrap_or(default)
    }

    fn min(&self, code: &str, default: f64) -> f64 {
        self.number(code, "min").unwrap_or(default)
    }

    fn unit(&self, code: &str) -> &str {
        self.values(code).and_then(|v| v["unit"].as_str()).unwrap_or_default()
    }

    fn range(&self, code: &str) -> Vec<String> {
        self.values(code).and_then(|v| v["range"].as_array()).map(|r| r.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
    }

    /// A reading at its scale (`scale` 1: 235 is 23.5).
    pub fn read(&self, code: &str, raw: &Value) -> Option<f64> {
        let n = raw.as_f64().or_else(|| raw.as_str()?.parse().ok())?;
        Some(n / 10f64.powi(self.scale(code)))
    }

    /// A value to send at its scale, kept within its range.
    fn write(&self, code: &str, value: f64) -> i64 {
        let raw = (value * 10f64.powi(self.scale(code))).round();
        let (min, max) = (self.number(code, "min").unwrap_or(f64::MIN), self.number(code, "max").unwrap_or(f64::MAX));
        raw.clamp(min, max) as i64
    }
}

/// The codes and values a device reports.
pub type Status = BTreeMap<String, Value>;

pub fn status(list: &Value) -> Status {
    list.as_array().into_iter().flatten().filter_map(|s| Some((s["code"].as_str()?.to_string(), s["value"].clone()))).collect()
}

pub type Command = (String, Value);

#[derive(Debug, Clone, PartialEq)]
pub enum Role {
    Relay(String),
    Light,
    Cover,
    Climate {
        aircon: bool,
    },
    Fan,
    Power,
    Sensors,
    /// A reading of its own: its code, its name and its unit.
    Reading(String, &'static str, &'static str),
}

/// One Breezone device of a Tuya device.
#[derive(Debug, Clone)]
pub struct Part {
    pub reference: String,
    pub name: String,
    pub role: Role,
    pub traits: Vec<&'static str>,
}

impl Part {
    pub fn info(&self) -> DeviceInfo {
        let kind = match self.role {
            Role::Relay(_) => "switch.relay",
            Role::Light => "light",
            Role::Cover => "shutter",
            Role::Climate { .. } => "climate.zone",
            Role::Fan => "fan",
            Role::Power | Role::Sensors | Role::Reading(..) => "sensor",
        };
        device(self.reference.clone(), kind, &self.traits, self.name.clone())
    }
}

const LIGHT_SWITCH: [&str; 2] = ["switch_led", "led_switch"];
const BRIGHT: [&str; 2] = ["bright_value_v2", "bright_value"];
const TEMP: [&str; 2] = ["temp_value_v2", "temp_value"];
const COLOUR: [&str; 2] = ["colour_data_v2", "colour_data"];
const LIGHT_CATEGORIES: [&str; 8] = ["dj", "dd", "xdd", "fwd", "dc", "fsd", "tgq", "tyndj"];
const CLIMATE_CATEGORIES: [&str; 6] = ["wk", "wkf", "kt", "qn", "wkcz", "rs"];
const FAN_CATEGORIES: [&str; 3] = ["fs", "fskg", "fsd"];
const POWER: [&str; 3] = ["cur_power", "cur_voltage", "cur_current"];
/// Readings of the sensors, by field of `environment.sensor`.
const ENVIRONMENT: [(&str, &[&str]); 5] = [
    ("temperature", &["va_temperature", "temp_current", "temp_indoor"]),
    ("humidity", &["va_humidity", "humidity_value", "humidity_current", "humidity_indoor"]),
    ("co2", &["co2_value"]),
    ("illuminance", &["bright_value", "illuminance_value"]),
    ("pressure", &["atmospheric_pressture", "pressure_value"]),
];
const BATTERY: [&str; 3] = ["battery_percentage", "va_battery", "battery_value"];
/// Detectors: code, trait, field, and whether a value says it is set off.
type Detector = (&'static str, &'static str, &'static str, fn(&Value) -> bool);
const DETECTORS: [Detector; 7] = [
    ("doorcontact_state", "sensor.contact@1", "open", |v| v.as_bool() == Some(true)),
    ("pir", "sensor.motion@1", "motion", |v| v.as_str() == Some("pir")),
    ("presence_state", "sensor.presence@1", "presence", |v| v.as_str() == Some("presence")),
    ("smoke_sensor_status", "sensor.smoke@1", "smoke", |v| v.as_str() == Some("alarm")),
    ("smoke_sensor_state", "sensor.smoke@1", "smoke", |v| matches!(v.as_str(), Some("1" | "alarm"))),
    ("watersensor_state", "sensor.leak@1", "leak", |v| matches!(v.as_str(), Some("1" | "alarm"))),
    ("shock_state", "sensor.vibration@1", "vibration", |v| matches!(v.as_str(), Some("vibration" | "drop" | "tilt"))),
];
const READINGS: [(&str, &str, &str); 3] = [("pm25_value", "PM2.5", "µg/m³"), ("voc_value", "COV", "ppm"), ("ch2o_value", "Formaldéhyde", "mg/m³")];

fn first<'a>(has: &impl Fn(&str) -> bool, codes: &[&'a str]) -> Option<&'a str> {
    codes.iter().copied().find(|c| has(c))
}

fn relay_codes(s: &Spec, status: &Status) -> Vec<String> {
    let mut codes: Vec<String> = status
        .keys()
        .chain(s.codes.keys())
        .filter(|c| {
            *c == "switch"
                || c.strip_prefix("switch_").is_some_and(|n| n.chars().all(|d| d.is_ascii_digit()))
                || c.strip_prefix("switch_usb").is_some_and(|n| n.chars().all(|d| d.is_ascii_digit()))
        })
        .filter(|c| s.codes.get(*c).is_none_or(|(t, _)| t.eq_ignore_ascii_case("boolean")))
        .cloned()
        .collect();
    codes.sort_by_key(|c| (c.contains("usb"), c.trim_start_matches(|ch: char| !ch.is_ascii_digit()).parse::<u32>().unwrap_or(0)));
    codes.dedup();
    codes
}

/// The Breezone devices of a Tuya device, and the codes left aside.
pub fn parts(id: &str, name: &str, category: &str, s: &Spec, status: &Status) -> (Vec<Part>, Vec<String>) {
    let has = |c: &str| status.contains_key(c) || s.codes.contains_key(c);
    let mut used: Vec<String> = vec![];
    let mut out: Vec<Part> = vec![];
    let take = |used: &mut Vec<String>, codes: &[&str]| used.extend(codes.iter().filter(|c| has(c)).map(|c| c.to_string()));

    let light = LIGHT_CATEGORIES.contains(&category) && first(&has, &LIGHT_SWITCH).is_some() || first(&has, &COLOUR).is_some();
    let climate = CLIMATE_CATEGORIES.contains(&category) && has("temp_set");
    let cover = has("percent_control") || (has("control") && s.range("control").iter().any(|v| v == "open"));
    let fan = FAN_CATEGORIES.contains(&category) && (has("fan_speed_percent") || has("fan_speed") || has("fan_switch"));
    if light {
        take(&mut used, &LIGHT_SWITCH);
        take(&mut used, &["work_mode"]);
        take(&mut used, &COLOUR);
        take(&mut used, &TEMP);
        if category != "ldcg" {
            take(&mut used, &BRIGHT);
        }
        out.push(Part { reference: String::new(), name: name.into(), role: Role::Light, traits: vec!["light@1"] });
    }
    if climate {
        let aircon = category == "kt";
        take(&mut used, &["switch", "temp_set", "temp_current", "mode", "humidity_current", "temp_unit_convert"]);
        take(&mut used, &BATTERY);
        out.push(Part { reference: String::new(), name: name.into(), role: Role::Climate { aircon }, traits: vec!["climate.zone@1"] });
    } else if cover {
        take(&mut used, &["control", "percent_control", "percent_state", "position"]);
        out.push(Part { reference: String::new(), name: name.into(), role: Role::Cover, traits: vec!["cover.position@1"] });
    } else if fan {
        take(&mut used, &["switch", "fan_switch", "fan_speed_percent", "fan_speed", "mode", "fan_mode", "switch_horizontal", "fan_direction"]);
        out.push(Part { reference: String::new(), name: name.into(), role: Role::Fan, traits: vec!["fan@1"] });
    }
    let relays: Vec<String> = relay_codes(s, status).into_iter().filter(|c| !used.contains(c)).collect();
    for code in &relays {
        let suffix = code.trim_start_matches("switch").trim_start_matches('_');
        let label = match suffix.strip_prefix("usb") {
            _ if relays.len() == 1 || suffix.is_empty() => name.to_string(),
            Some(u) => format!("{name} USB {u}"),
            None => format!("{name} {suffix}"),
        };
        out.push(Part { reference: code.clone(), name: label, role: Role::Relay(code.clone()), traits: vec!["switch.relay@1"] });
    }
    used.extend(relays);
    if POWER.iter().any(|c| has(c)) {
        take(&mut used, &POWER);
        take(&mut used, &["add_ele"]);
        match out.iter_mut().filter(|p| matches!(p.role, Role::Relay(_))).collect::<Vec<_>>()[..] {
            [ref mut only] => only.traits.push("energy.power@1"),
            _ => out.push(Part { reference: "power".into(), name: name.into(), role: Role::Power, traits: vec!["energy.power@1"] }),
        }
    }
    if !climate {
        let mut traits = vec![];
        for (field, codes) in ENVIRONMENT {
            let codes: Vec<&str> = codes.iter().copied().filter(|c| !used.iter().any(|u| u == c)).collect();
            if field == "illuminance" && category != "ldcg" && !has("illuminance_value") {
                continue;
            }
            if first(&has, &codes).is_some() {
                take(&mut used, &codes);
                if traits.is_empty() {
                    traits.push("environment.sensor@1");
                }
            }
        }
        for (code, t, _, _) in DETECTORS {
            if has(code) && !traits.contains(&t) {
                traits.push(t);
                take(&mut used, &[code]);
            }
        }
        if !traits.is_empty() {
            take(&mut used, &BATTERY);
            take(&mut used, &["battery_state"]);
            out.push(Part { reference: "sensors".into(), name: name.into(), role: Role::Sensors, traits });
        }
    }
    for (code, label, unit) in READINGS {
        if has(code) {
            take(&mut used, &[code]);
            out.push(Part { reference: code.into(), name: format!("{name} {label}"), role: Role::Reading(code.into(), label, unit), traits: vec!["generic.sensor@1"] });
        }
    }
    // One device takes the id of its Tuya device; several are told apart by their codes.
    let single = out.len() == 1;
    for p in &mut out {
        p.reference = if single || p.reference.is_empty() { id.to_string() } else { format!("{id}/{}", p.reference) };
    }
    let mut left: Vec<String> = status.keys().filter(|c| !used.contains(c)).cloned().collect();
    left.sort();
    (out, left)
}

fn as_bool(v: Option<&Value>) -> Option<bool> {
    v.and_then(|v| v.as_bool().or_else(|| v.as_str().map(|s| s == "true" || s == "1")))
}

/// Hue (0–360), saturation and value (0–1) as `#rrggbb`.
fn rgb(h: f64, s: f64, v: f64) -> String {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h.rem_euclid(360.0) / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let byte = |n: f64| ((n + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
}

fn hsv(color: &str) -> Option<(f64, f64, f64)> {
    let c = color.strip_prefix('#').filter(|c| c.len() == 6)?;
    let byte = |i: usize| u8::from_str_radix(&c[i..i + 2], 16).ok().map(|b| f64::from(b) / 255.0);
    let (r, g, b) = (byte(0)?, byte(2)?, byte(4)?);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    Some((h, if max == 0.0 { 0.0 } else { d / max }, max))
}

/// The colour of a light, which Tuya gives as JSON (often in a string).
fn colour(v: Option<&Value>) -> Option<Value> {
    match v? {
        Value::String(s) => serde_json::from_str(s).ok(),
        o @ Value::Object(_) => Some(o.clone()),
        _ => None,
    }
}

const WARM_K: f64 = 2700.0;
const COLD_K: f64 = 6500.0;

/// The modes of an air conditioner, Tuya's and Breezone's.
const AIRCON_MODES: [(&str, &str); 5] = [("cold", "cooling"), ("hot", "heating"), ("wet", "dry"), ("wind", "fan"), ("auto", "auto")];

pub fn state(part: &Part, s: &Spec, status: &Status) -> State {
    let mut out = Map::new();
    let has = |c: &str| status.contains_key(c);
    let num = |c: &str| status.get(c).and_then(|v| s.read(c, v));
    match &part.role {
        Role::Relay(code) => {
            out.insert("on".into(), json!(as_bool(status.get(code)).unwrap_or(false)));
        }
        Role::Light => {
            let on = first(&has, &LIGHT_SWITCH).and_then(|c| as_bool(status.get(c))).unwrap_or(false);
            out.insert("on".into(), json!(on));
            let colour_mode = status.get("work_mode").and_then(Value::as_str) == Some("colour");
            let bright = first(&has, &BRIGHT);
            match (colour_mode, first(&has, &COLOUR)) {
                (true, Some(code)) => {
                    if let Some(c) = colour(status.get(code)) {
                        let full = if code.ends_with("v2") { 1000.0 } else { 255.0 };
                        let (h, sat, val) = (c["h"].as_f64().unwrap_or(0.0), c["s"].as_f64().unwrap_or(0.0) / full, c["v"].as_f64().unwrap_or(full) / full);
                        out.insert("color".into(), json!(rgb(h, sat, 1.0)));
                        out.insert("brightness".into(), json!((val * 100.0).round().clamp(0.0, 100.0) as i64));
                    }
                    out.insert("mode".into(), json!("color"));
                }
                _ => {
                    if let Some(code) = bright {
                        if let Some(v) = status.get(code).and_then(Value::as_f64) {
                            out.insert("brightness".into(), json!((v / s.max(code, if code.ends_with("v2") { 1000.0 } else { 255.0 }) * 100.0).round().clamp(0.0, 100.0) as i64));
                        }
                    }
                    if let Some(code) = first(&has, &TEMP) {
                        if let Some(v) = status.get(code).and_then(Value::as_f64) {
                            let max = s.max(code, if code.ends_with("v2") { 1000.0 } else { 255.0 });
                            out.insert("color_temp".into(), json!(((WARM_K + v / max * (COLD_K - WARM_K)) / 10.0).round() as i64 * 10));
                        }
                    }
                    if first(&has, &COLOUR).is_some() {
                        out.insert("mode".into(), json!("white"));
                    }
                }
            }
            if first(&|c: &str| has(c) || s.codes.contains_key(c), &TEMP).is_some() {
                out.insert("color_temp_min".into(), json!(WARM_K as i64));
                out.insert("color_temp_max".into(), json!(COLD_K as i64));
            }
        }
        Role::Cover => {
            if let Some(p) = num("percent_state").or_else(|| num("percent_control")).or_else(|| num("position")) {
                out.insert("position".into(), json!(p.round().clamp(0.0, 100.0) as i64));
            } else {
                out.insert("position".into(), json!(if status.get("control").and_then(Value::as_str) == Some("close") { 0 } else { 100 }));
            }
            if let Some(p) = num("percent_control") {
                out.insert("target".into(), json!(p.round().clamp(0.0, 100.0) as i64));
            }
            out.insert("stoppable".into(), json!(s.range("control").iter().any(|v| v == "stop") || has("control")));
        }
        Role::Climate { aircon } => {
            let fahrenheit = status.get("temp_unit_convert").and_then(Value::as_str) == Some("f") || s.unit("temp_set").contains('F');
            let celsius = |f: f64| if fahrenheit { ((f - 32.0) / 1.8 * 10.0).round() / 10.0 } else { f };
            let on = as_bool(status.get("switch")).unwrap_or(true);
            out.insert("on".into(), json!(on));
            if let Some(t) = num("temp_current") {
                out.insert("room_temp".into(), json!(celsius(t)));
            }
            if let Some(t) = num("temp_set") {
                out.insert("setpoint".into(), json!(celsius(t)));
            }
            if let Some(h) = num("humidity_current") {
                out.insert("humidity".into(), json!(h.round() as i64));
            }
            let mode = if !on {
                "stop"
            } else if *aircon {
                let tuya = status.get("mode").and_then(Value::as_str).unwrap_or("auto");
                AIRCON_MODES.iter().find(|(t, _)| *t == tuya).map(|(_, b)| *b).unwrap_or("auto")
            } else {
                "heating"
            };
            out.insert("mode".into(), json!(mode));
            let (room, set) = (num("temp_current"), num("temp_set"));
            let demand = match (mode, room, set) {
                ("heating", Some(r), Some(sp)) => r < sp,
                ("cooling", Some(r), Some(sp)) => r > sp,
                ("dry" | "fan" | "auto", _, _) => true,
                _ => false,
            };
            out.insert("demand".into(), json!(demand));
            if let Some(b) = first(&has, &BATTERY).and_then(num) {
                out.insert("battery".into(), json!(b));
            }
        }
        Role::Fan => {
            let on = as_bool(status.get("switch").or_else(|| status.get("fan_switch"))).unwrap_or(false);
            out.insert("on".into(), json!(on));
            if let Some(v) = num("fan_speed_percent") {
                let (min, max) = (s.min("fan_speed_percent", 1.0), s.max("fan_speed_percent", 100.0));
                out.insert("speed".into(), json!(if max <= 100.0 && min <= 1.0 && max > 10.0 { v.round() as i64 } else { (v / max * 100.0).round() as i64 }));
            } else if let Some(raw) = status.get("fan_speed") {
                let levels = s.range("fan_speed");
                let at = raw.as_str().and_then(|r| levels.iter().position(|l| l == r));
                if let (Some(at), false) = (at, levels.is_empty()) {
                    out.insert("speed".into(), json!(((at + 1) as f64 / levels.len() as f64 * 100.0).round() as i64));
                } else if let Some(v) = s.read("fan_speed", raw) {
                    out.insert("speed".into(), json!((v / s.max("fan_speed", 100.0) * 100.0).round() as i64));
                }
            }
            let mode = if has("mode") { "mode" } else { "fan_mode" };
            let presets = s.range(mode);
            if !presets.is_empty() {
                out.insert("presets".into(), json!(presets));
                if let Some(p) = status.get(mode).and_then(Value::as_str) {
                    out.insert("preset".into(), json!(p));
                }
            }
            if let Some(o) = as_bool(status.get("switch_horizontal")) {
                out.insert("oscillating".into(), json!(o));
            }
            if let Some(d) = status.get("fan_direction").and_then(Value::as_str) {
                out.insert("direction".into(), json!(if d == "reverse" { "reverse" } else { "forward" }));
            }
        }
        Role::Power | Role::Sensors | Role::Reading(..) => {}
    }
    if part.traits.contains(&"energy.power@1") {
        if let Some(p) = num("cur_power") {
            out.insert("power".into(), json!(p));
        } else {
            out.insert("power".into(), json!(0));
        }
        if let Some(v) = num("cur_voltage") {
            out.insert("voltage".into(), json!(v));
        }
        if let Some(a) = num("cur_current") {
            out.insert("current".into(), json!(if s.unit("cur_current").eq_ignore_ascii_case("a") { a } else { a / 1000.0 }));
        }
    }
    if part.role == Role::Sensors {
        for (field, codes) in ENVIRONMENT {
            if let Some(v) = codes.iter().find_map(|c| num(c)) {
                if field != "illuminance" || part.traits.contains(&"environment.sensor@1") {
                    out.insert(field.into(), json!(v));
                }
            }
        }
        if !part.traits.contains(&"environment.sensor@1") {
            for (field, _) in ENVIRONMENT {
                out.remove(field);
            }
        }
        for (code, t, field, set) in DETECTORS {
            if part.traits.contains(&t) && !out.contains_key(field) {
                if let Some(v) = status.get(code) {
                    out.insert(field.into(), json!(set(v)));
                }
            }
        }
        let battery = first(&has, &BATTERY).and_then(num).or_else(|| match status.get("battery_state").and_then(Value::as_str) {
            Some("low") => Some(10.0),
            Some("middle") => Some(50.0),
            Some("high") => Some(100.0),
            _ => None,
        });
        if let Some(b) = battery {
            out.insert("battery".into(), json!(b));
        }
    }
    if let Role::Reading(code, _, unit) = &part.role {
        if let Some(v) = num(code) {
            out.insert("value".into(), json!(v));
        }
        out.insert("unit".into(), json!(unit));
    }
    out
}

/// The commands of an action, from the device's current status.
pub fn commands(part: &Part, s: &Spec, status: &Status, action: &str, p: &State) -> Option<Vec<Command>> {
    let has = |c: &str| status.contains_key(c) || s.codes.contains_key(c);
    let mut out: Vec<Command> = vec![];
    let on = p.get("on").and_then(Value::as_bool);
    match (&part.role, action) {
        (Role::Relay(code), "set") => out.push((code.clone(), json!(on?))),
        (Role::Light, "set") => {
            if let Some(on) = on {
                out.push((first(&has, &LIGHT_SWITCH)?.into(), json!(on)));
            }
            if on == Some(false) {
                return Some(out);
            }
            let brightness = p.get("brightness").and_then(Value::as_f64);
            let colour_now = status.get("work_mode").and_then(Value::as_str) == Some("colour");
            if let Some((code, (h, sat, _))) = p.get("color").and_then(Value::as_str).and_then(hsv).zip(first(&has, &COLOUR)).map(|(c, code)| (code, c)) {
                let full = if code.ends_with("v2") { 1000.0 } else { 255.0 };
                let val = brightness.map(|b| b / 100.0).or_else(|| colour(status.get(code)).and_then(|c| c["v"].as_f64()).map(|v| v / full)).unwrap_or(1.0);
                out.push(("work_mode".into(), json!("colour")));
                out.push((code.into(), json!({"h": h.round() as i64, "s": (sat * full).round() as i64, "v": (val * full).round().max(1.0) as i64})));
            } else if let Some(k) = p.get("color_temp").and_then(Value::as_f64) {
                let code = first(&has, &TEMP)?;
                let max = s.max(code, if code.ends_with("v2") { 1000.0 } else { 255.0 });
                if has("work_mode") {
                    out.push(("work_mode".into(), json!("white")));
                }
                out.push((code.into(), json!(((k - WARM_K) / (COLD_K - WARM_K) * max).round().clamp(0.0, max) as i64)));
                if let (Some(b), Some(code)) = (brightness, first(&has, &BRIGHT)) {
                    let max = s.max(code, if code.ends_with("v2") { 1000.0 } else { 255.0 });
                    out.push((code.into(), json!((b / 100.0 * max).round().max(s.min(code, 0.0)) as i64)));
                }
            } else if let Some(b) = brightness {
                match (colour_now, first(&has, &COLOUR)) {
                    (true, Some(code)) => {
                        let full = if code.ends_with("v2") { 1000.0 } else { 255.0 };
                        let c = colour(status.get(code)).unwrap_or(json!({"h": 0, "s": 0}));
                        out.push((code.into(), json!({"h": c["h"].as_i64().unwrap_or(0), "s": c["s"].as_i64().unwrap_or(0), "v": (b / 100.0 * full).round().max(1.0) as i64})));
                    }
                    _ => {
                        let code = first(&has, &BRIGHT)?;
                        let max = s.max(code, if code.ends_with("v2") { 1000.0 } else { 255.0 });
                        out.push((code.into(), json!((b / 100.0 * max).round().max(s.min(code, 0.0)) as i64)));
                    }
                }
            }
        }
        (Role::Cover, "set") => {
            let position = p.get("position").and_then(Value::as_f64)?;
            if has("percent_control") {
                out.push(("percent_control".into(), json!(s.write("percent_control", position))));
            } else {
                out.push(("control".into(), json!(if position >= 50.0 { "open" } else { "close" })));
            }
        }
        (Role::Cover, "stop") => out.push(("control".into(), json!("stop"))),
        (Role::Climate { aircon }, "set") => {
            let fahrenheit = status.get("temp_unit_convert").and_then(Value::as_str) == Some("f") || s.unit("temp_set").contains('F');
            let mode = p.get("mode").and_then(Value::as_str);
            let on = match mode {
                Some("stop") => Some(false),
                Some(_) => Some(true),
                None => on,
            };
            if let Some(on) = on.filter(|_| has("switch")) {
                out.push(("switch".into(), json!(on)));
            }
            if let (true, Some(m)) = (*aircon, mode) {
                if let Some((tuya, _)) = AIRCON_MODES.iter().find(|(_, b)| *b == m) {
                    out.push(("mode".into(), json!(tuya)));
                }
            }
            if let Some(t) = p.get("setpoint").and_then(Value::as_f64) {
                let t = if fahrenheit { t * 1.8 + 32.0 } else { t };
                out.push(("temp_set".into(), json!(s.write("temp_set", t))));
            }
        }
        (Role::Fan, "set") => {
            if let Some(on) = on {
                out.push((if has("switch") { "switch" } else { "fan_switch" }.into(), json!(on)));
            }
            if let Some(speed) = p.get("speed").and_then(Value::as_f64) {
                if has("fan_speed_percent") {
                    let (min, max) = (s.min("fan_speed_percent", 1.0), s.max("fan_speed_percent", 100.0));
                    let v = if max <= 100.0 && min <= 1.0 && max > 10.0 { speed } else { (speed / 100.0 * max).ceil() };
                    out.push(("fan_speed_percent".into(), json!(v.clamp(min, max) as i64)));
                } else if has("fan_speed") {
                    let levels = s.range("fan_speed");
                    if levels.is_empty() {
                        let max = s.max("fan_speed", 100.0);
                        out.push(("fan_speed".into(), json!(((speed / 100.0 * max).ceil()).clamp(s.min("fan_speed", 1.0), max) as i64)));
                    } else {
                        let at = ((speed / 100.0 * levels.len() as f64).ceil() as usize).clamp(1, levels.len()) - 1;
                        out.push(("fan_speed".into(), json!(levels[at])));
                    }
                }
            }
            if let Some(preset) = p.get("preset").and_then(Value::as_str) {
                let mode = if has("mode") { "mode" } else { "fan_mode" };
                if s.range(mode).iter().any(|m| m == preset) {
                    out.push((mode.into(), json!(preset)));
                }
            }
            if let Some(o) = p.get("oscillating").and_then(Value::as_bool) {
                out.push(("switch_horizontal".into(), json!(o)));
            }
            if let Some(d) = p.get("direction").and_then(Value::as_str) {
                out.push(("fan_direction".into(), json!(d)));
            }
        }
        _ => return None,
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
pub(crate) fn hex_of(h: f64, s: f64, v: f64) -> String {
    rgb(h, s, v)
}
