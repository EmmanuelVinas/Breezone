//! A device of eWeLink as Breezone devices, from its parameters (`params`) and its kind of
//! firmware (`uiid`, as Home Assistant's SonoffLAN reads them): relays (`switch`, or `switches`
//! by outlet), their power, a dimmer (Sonoff D1), a door sensor (DW2), temperature and humidity
//! (TH). The rest is left aside.

use breezone_module_sdk::{device, serde_json, DeviceInfo, State, Value};
use serde_json::{json, Map};

pub type Params = Map<String, Value>;

#[derive(Debug, Clone, PartialEq)]
pub enum Role {
    /// `switch` (`None`), or the outlet of `switches`.
    Relay(Option<usize>),
    /// Sonoff D1: `switch` and `brightness` (0 to 100).
    Dimmer,
    /// DW2: `switch` "on" when open.
    Door,
    Sensors,
    /// The power of a device whose relays are many, or none.
    Power,
}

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
            Role::Dimmer => "light",
            Role::Door | Role::Sensors | Role::Power => "sensor",
        };
        device(self.reference.clone(), kind, &self.traits, self.name.clone())
    }
}

/// Outlets of the firmwares with `switches`, when their list says more (it always holds 4).
fn outlets(uiid: i64) -> Option<usize> {
    Some(match uiid {
        77 | 78 | 81 | 107 | 138 | 160 | 209 | 268 => 1,
        2 | 7 | 29 | 82 | 126 | 161 | 165 | 210 => 2,
        3 | 8 | 30 | 83 | 162 | 211 => 3,
        4 | 9 | 31 | 84 | 130 | 212 | 262 => 4,
        _ => return None,
    })
}

/// Firmwares whose power, voltage and current are in hundredths.
const HUNDREDTHS: [i64; 3] = [190, 262, 276];
const DIMMER: i64 = 44;
const DOORS: [i64; 2] = [102, 154];

/// A number of the parameters, given as a number or as text ("12.5"; "unavailable" is none).
fn number(p: &Params, key: &str) -> Option<f64> {
    let v = p.get(key)?;
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n: &f64| n.is_finite())
}

fn on(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str) == Some("on")
}

/// The power of an outlet (`actPow_00`, by outlet: DualR3, SPM) or of the device (`power`).
fn power(uiid: i64, p: &Params, outlet: Option<usize>) -> Option<(f64, Option<f64>, Option<f64>)> {
    match outlet {
        Some(n) if p.contains_key(&format!("actPow_{n:02}")) => {
            let at = |k: &str| number(p, &format!("{k}_{n:02}")).map(|v| v / 100.0);
            Some((at("actPow")?, at("voltage"), at("current")))
        }
        _ => {
            let scale = if HUNDREDTHS.contains(&uiid) { 100.0 } else { 1.0 };
            let at = |k: &str| number(p, k).map(|v| v / scale);
            Some((at("power")?, at("voltage"), at("current")))
        }
    }
}

const TEMPERATURE: [&str; 2] = ["currentTemperature", "temperature"];
const HUMIDITY: [&str; 2] = ["currentHumidity", "humidity"];

fn first(p: &Params, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|k| number(p, k))
}

/// The Breezone devices of a device of eWeLink, references prefixed by its id.
pub fn parts(id: &str, name: &str, uiid: i64, p: &Params) -> Vec<Part> {
    let mut out = vec![];
    if uiid == DIMMER {
        out.push(Part { reference: id.into(), name: name.into(), role: Role::Dimmer, traits: vec!["light@1"] });
    } else if DOORS.contains(&uiid) {
        out.push(Part { reference: id.into(), name: name.into(), role: Role::Door, traits: vec!["sensor.contact@1"] });
    } else if let Some(list) = p.get("switches").and_then(Value::as_array) {
        let count = outlets(uiid).unwrap_or(list.len()).clamp(1, 4);
        for n in 0..count {
            let mut traits = vec!["switch.relay@1"];
            if p.contains_key(&format!("actPow_{n:02}")) {
                traits.push("energy.power@1");
            }
            let (reference, label) = if count == 1 { (id.to_string(), name.to_string()) } else { (format!("{id}-{}", n + 1), format!("{name} {}", n + 1)) };
            out.push(Part { reference, name: label, role: Role::Relay(Some(n)), traits });
        }
    } else if p.contains_key("switch") {
        out.push(Part { reference: id.into(), name: name.into(), role: Role::Relay(None), traits: vec!["switch.relay@1"] });
    }
    if p.contains_key("power") {
        match &mut out[..] {
            [only] if matches!(only.role, Role::Relay(_)) => only.traits.push("energy.power@1"),
            _ => out.push(Part { reference: format!("{id}-power"), name: name.into(), role: Role::Power, traits: vec!["energy.power@1"] }),
        }
    }
    if TEMPERATURE.iter().chain(&HUMIDITY).any(|k| p.contains_key(*k)) {
        out.push(Part { reference: format!("{id}-sensors"), name: name.into(), role: Role::Sensors, traits: vec!["environment.sensor@1"] });
    }
    out
}

/// The state of a part, from the device's parameters.
pub fn state(part: &Part, uiid: i64, p: &Params) -> State {
    let mut out = Map::new();
    match part.role {
        Role::Relay(None) => {
            out.insert("on".into(), json!(on(p.get("switch"))));
        }
        Role::Relay(Some(n)) => {
            let state = p.get("switches").and_then(Value::as_array).and_then(|l| l.iter().find(|s| s["outlet"].as_u64() == Some(n as u64)));
            out.insert("on".into(), json!(on(state.map(|s| &s["switch"]))));
        }
        Role::Dimmer => {
            out.insert("on".into(), json!(on(p.get("switch"))));
            if let Some(b) = number(p, "brightness") {
                out.insert("brightness".into(), json!(b.round().clamp(0.0, 100.0) as i64));
            }
        }
        Role::Door => {
            out.insert("open".into(), json!(on(p.get("switch"))));
        }
        Role::Sensors => {
            if let Some(t) = first(p, &TEMPERATURE) {
                out.insert("temperature".into(), json!((t * 10.0).round() / 10.0));
            }
            if let Some(h) = first(p, &HUMIDITY) {
                out.insert("humidity".into(), json!(h.round()));
            }
        }
        Role::Power => {}
    }
    if part.traits.contains(&"energy.power@1") {
        let outlet = match part.role {
            Role::Relay(n) => n,
            _ => None,
        };
        if let Some((w, v, a)) = power(uiid, p, outlet) {
            out.insert("power".into(), json!((w * 10.0).round() / 10.0));
            if let Some(v) = v {
                out.insert("voltage".into(), json!((v * 10.0).round() / 10.0));
            }
            if let Some(a) = a {
                out.insert("current".into(), json!((a * 1000.0).round() / 1000.0));
            }
        }
    }
    out
}

/// The parameters of an order (the same on the local network and through the cloud).
pub fn order(part: &Part, action: &str, params: &State) -> Option<Params> {
    let word = |b: bool| json!(if b { "on" } else { "off" });
    let mut out = Map::new();
    match (&part.role, action) {
        (Role::Relay(None), "set") => {
            out.insert("switch".into(), word(params.get("on")?.as_bool()?));
        }
        (Role::Relay(Some(n)), "set") => {
            out.insert("switches".into(), json!([{"switch": word(params.get("on")?.as_bool()?), "outlet": n}]));
        }
        (Role::Dimmer, "set") => {
            let brightness = params.get("brightness").and_then(Value::as_i64);
            let on = params.get("on").and_then(Value::as_bool).unwrap_or(brightness.is_some_and(|b| b > 0));
            // The brightness only with "on", in one message (the D1 refuses it otherwise).
            match brightness.filter(|_| on) {
                Some(b) => {
                    out.insert("switch".into(), word(true));
                    out.insert("brightness".into(), json!(b.clamp(1, 100)));
                    out.insert("mode".into(), json!(0));
                }
                None => {
                    out.insert("switch".into(), word(on));
                }
            }
        }
        _ => return None,
    }
    Some(out)
}

/// What an order changes in the parameters kept, until the device says otherwise.
pub fn apply(kept: &mut Params, order: &Params) {
    for (k, v) in order {
        if k == "switches" {
            let list = kept.entry("switches").or_insert_with(|| json!([]));
            for s in v.as_array().into_iter().flatten() {
                let Some(items) = list.as_array_mut() else { continue };
                match items.iter_mut().find(|i| i["outlet"] == s["outlet"]) {
                    Some(i) => *i = s.clone(),
                    None => items.push(s.clone()),
                }
            }
        } else {
            kept.insert(k.clone(), v.clone());
        }
    }
}
