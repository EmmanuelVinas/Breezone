//! WiZ bulbs, plugs and ceiling fans (and the brands sold with WiZ inside: Philips Smart Wi-Fi,
//! Trio, Lednify…), on the local network: JSON over UDP on port 38899, as `pywizlight` (Home
//! Assistant) does. `getPilot` gives the state, `setPilot` changes it; the model, read once,
//! tells a colour bulb from a white one, a plug or a fan.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const PORT: u16 = 38899;
const ANSWER_MS: u32 = 700;
const TRIES: usize = 3;

/// The scenes of WiZ, by their number.
const SCENES: &[(u64, &str)] = &[
    (1, "Ocean"),
    (2, "Romance"),
    (3, "Sunset"),
    (4, "Party"),
    (5, "Fireplace"),
    (6, "Cozy"),
    (7, "Forest"),
    (8, "Pastel colors"),
    (9, "Wake-up"),
    (10, "Bedtime"),
    (11, "Warm white"),
    (12, "Daylight"),
    (13, "Cool white"),
    (14, "Night light"),
    (15, "Focus"),
    (16, "Relax"),
    (17, "True colors"),
    (18, "TV time"),
    (19, "Plantgrowth"),
    (20, "Spring"),
    (21, "Summer"),
    (22, "Fall"),
    (23, "Deep dive"),
    (24, "Jungle"),
    (25, "Mojito"),
    (26, "Club"),
    (27, "Christmas"),
    (28, "Halloween"),
    (29, "Candlelight"),
    (30, "Golden white"),
    (31, "Pulse"),
    (32, "Steampunk"),
    (33, "Diwali"),
    (34, "White"),
    (35, "Alarm"),
    (36, "Snowy sky"),
];
/// The scenes a white bulb plays (the others need colours).
const WHITE_SCENES: &[u64] = &[6, 9, 10, 11, 12, 13, 14, 15, 16, 29, 30, 31];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Red, green, blue and whites.
    Color,
    /// Warm and cool whites.
    Tunable,
    /// One white.
    Dimmable,
    Socket,
    /// A ceiling fan with a dimmable light.
    Fan,
}

/// What the module name says (`ESP01_SHRGB1C_31`, `ESP10_SOCKET_06`…).
pub fn kind_of(module: &str) -> Kind {
    if module.contains("RGB") {
        Kind::Color
    } else if module.contains("SOCKET") {
        Kind::Socket
    } else if module.contains("FANDIM") || module.contains("DDTW") {
        Kind::Fan
    } else if module.contains("TW") {
        Kind::Tunable
    } else {
        Kind::Dimmable
    }
}

#[derive(Clone, Debug)]
struct Model {
    kind: Kind,
    name: String,
    firmware: Option<String>,
    mac: String,
    kelvin: (i64, i64),
    fan_speeds: i64,
    power: bool,
}

pub struct Wiz {
    host: String,
    mac: Option<String>,
    model: RefCell<Option<Model>>,
}

fn port_of(host: &str) -> String {
    if host.contains(':') {
        host.to_string()
    } else {
        format!("{host}:{PORT}")
    }
}

/// `#rrggbb` of red, green and blue.
fn hex(r: i64, g: i64, b: i64) -> String {
    format!("#{:02x}{:02x}{:02x}", r.clamp(0, 255), g.clamp(0, 255), b.clamp(0, 255))
}

fn rgb(color: &str) -> Option<(i64, i64, i64)> {
    let c = color.trim_start_matches('#');
    if c.len() != 6 {
        return None;
    }
    let part = |i: usize| i64::from_str_radix(&c[i..i + 2], 16).ok();
    Some((part(0)?, part(2)?, part(4)?))
}

impl Wiz {
    /// A question and the bulb's answer (`result`), tried a few times: UDP may lose either.
    fn call(&self, method: &str, params: Value) -> Result<Value> {
        let sub = host::udp(&format!("udp://{}", port_of(&self.host)))?;
        let message = json!({"method": method, "params": params}).to_string();
        let mut answer = None;
        'tries: for _ in 0..TRIES {
            host::send(sub, message.as_bytes())?;
            while let Ok(bytes) = host::receive(sub, ANSWER_MS) {
                let Ok(v) = serde_json::from_slice::<Value>(&bytes) else { continue };
                if v["method"] == method {
                    answer = Some(v);
                    break 'tries;
                }
            }
        }
        host::unsubscribe(sub);
        let v = answer.ok_or_else(|| Error::Unreachable(format!("no WiZ device answers at {}", self.host)))?;
        if let Some(e) = v.get("error") {
            return Err(Error::Unsupported(format!("{method}: {}", e["message"].as_str().unwrap_or("refused"))));
        }
        Ok(v["result"].clone())
    }

    fn model(&self) -> Result<Model> {
        if let Some(m) = self.model.borrow().clone() {
            return Ok(m);
        }
        let system = self.call("getSystemConfig", json!({}))?;
        let mac = system["mac"].as_str().unwrap_or_default().to_lowercase();
        if let Some(expected) = &self.mac {
            if !mac.is_empty() && mac != *expected {
                return Err(Error::Unreachable(format!("{} is now another WiZ device ({mac}): give its new address", self.host)));
            }
        }
        let module = system["moduleName"].as_str().unwrap_or_default();
        let kind = kind_of(module);
        // The model's own range of whites and fan speeds, on firmwares 1.22 and later.
        let config = self.call("getModelConfig", json!({})).unwrap_or(Value::Null);
        let range: Vec<i64> = ["cctRange", "extRange", "whiteRange"]
            .iter()
            .find_map(|k| config[k].as_array().filter(|a| !a.is_empty()))
            .map(|a| a.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default();
        let kelvin = match (range.iter().min(), range.iter().max()) {
            (Some(&lo), Some(&hi)) if lo < hi => (lo, hi),
            _ if kind == Kind::Color => (2200, 6500),
            _ => (2700, 6500),
        };
        let fan_speeds = config["fanSpeed"].as_i64().unwrap_or(6);
        let power = kind == Kind::Socket && self.call("getPower", json!({})).is_ok_and(|p| p["power"].is_number());
        let name = match kind {
            Kind::Color => "WiZ couleur",
            Kind::Tunable => "WiZ blanc réglable",
            Kind::Dimmable => "WiZ blanc",
            Kind::Socket => "Prise WiZ",
            Kind::Fan => "Ventilateur WiZ",
        };
        let m = Model { kind, name: name.into(), firmware: system["fwVersion"].as_str().map(str::to_string), mac, kelvin, fan_speeds, power };
        *self.model.borrow_mut() = Some(m.clone());
        Ok(m)
    }

    fn scenes(kind: Kind) -> Vec<&'static str> {
        SCENES.iter().filter(|(id, _)| kind == Kind::Color || WHITE_SCENES.contains(id)).map(|(_, n)| *n).collect()
    }
}

impl Driver for Wiz {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address of the WiZ device is required".into()))?;
        let mac = config["device_id"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()).filter(|m| !m.is_empty());
        Ok(Wiz { host: host.to_string(), mac, model: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let m = self.model()?;
        let mut devices = vec![];
        match m.kind {
            Kind::Socket => {
                let traits: &[&str] = if m.power { &["switch.relay@1", "energy.power@1"] } else { &["switch.relay@1"] };
                devices.push(device("plug", "switch.relay", traits, m.name.clone()));
            }
            Kind::Fan => {
                devices.push(device("light", "light", &["light@1"], format!("{} lumière", m.name)));
                devices.push(device("fan", "fan", &["fan@1"], m.name.clone()));
            }
            _ => devices.push(device("light", "light", &["light@1"], m.name.clone())),
        }
        if matches!(m.kind, Kind::Color | Kind::Tunable) {
            devices.push(device("scene", "select", &["generic.select@1"], format!("{} scène", m.name)));
        }
        Ok(Described { model: m.name.clone(), firmware: m.firmware.clone(), identity: Some(format!("wiz-{}", m.mac)), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let m = self.model()?;
        let p = self.call("getPilot", json!({}))?;
        let on = p["state"].as_bool().unwrap_or(false);
        let mut out = vec![];
        let mut light = State::new();
        light.insert("on".into(), json!(on));
        if let Some(d) = p["dimming"].as_i64() {
            light.insert("brightness".into(), json!(d.clamp(0, 100)));
        }
        if matches!(m.kind, Kind::Color | Kind::Tunable) {
            light.insert("color_temp_min".into(), json!(m.kelvin.0));
            light.insert("color_temp_max".into(), json!(m.kelvin.1));
            if let Some(t) = p["temp"].as_i64() {
                light.insert("color_temp".into(), json!(t));
                light.insert("mode".into(), json!("white"));
            }
        }
        if m.kind == Kind::Color {
            if let (Some(r), Some(g), Some(b)) = (p["r"].as_i64(), p["g"].as_i64(), p["b"].as_i64()) {
                light.insert("color".into(), json!(hex(r, g, b)));
                light.insert("mode".into(), json!("color"));
            }
        }
        match m.kind {
            Kind::Socket => {
                let mut plug = State::new();
                plug.insert("on".into(), json!(on));
                if m.power {
                    if let Some(mw) = self.call("getPower", json!({})).ok().and_then(|r| r["power"].as_f64()) {
                        plug.insert("power".into(), json!(mw / 1000.0));
                    }
                }
                out.push(("plug".into(), plug));
            }
            Kind::Fan => {
                let mut fan = State::new();
                fan.insert("on".into(), json!(p["fanState"].as_i64() == Some(1)));
                if let Some(s) = p["fanSpeed"].as_i64() {
                    fan.insert("speed".into(), json!((s * 100 / m.fan_speeds.max(1)).clamp(0, 100)));
                }
                if let Some(r) = p["fanRevrs"].as_i64() {
                    fan.insert("direction".into(), json!(if r == 1 { "reverse" } else { "forward" }));
                }
                out.push(("fan".into(), fan));
                out.push(("light".into(), light));
            }
            _ => out.push(("light".into(), light)),
        }
        if matches!(m.kind, Kind::Color | Kind::Tunable) {
            let options = Wiz::scenes(m.kind);
            let current = p["sceneId"].as_u64().and_then(|id| SCENES.iter().find(|(i, _)| *i == id)).map(|(_, n)| *n).unwrap_or("");
            out.push(("scene".into(), State::from_iter([("value".to_string(), json!(current)), ("options".to_string(), json!(options))])));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let m = self.model()?;
        let mut pilot = serde_json::Map::new();
        match (reference, trait_name, action) {
            ("light", "light", "set") => {
                if let Some(on) = params.get("on").and_then(Value::as_bool) {
                    pilot.insert("state".into(), json!(on));
                }
                if let Some(b) = params.get("brightness").and_then(Value::as_f64) {
                    if b <= 0.0 {
                        pilot.insert("state".into(), json!(false));
                    } else {
                        pilot.insert("dimming".into(), json!((b.round() as i64).clamp(10, 100)));
                        pilot.insert("state".into(), json!(true));
                    }
                }
                if let Some(color) = params.get("color").and_then(Value::as_str).filter(|_| m.kind == Kind::Color) {
                    let (r, g, b) = rgb(color).ok_or_else(|| Error::Invalid(format!("{color}: not a colour")))?;
                    pilot.extend([("r".into(), json!(r)), ("g".into(), json!(g)), ("b".into(), json!(b)), ("state".into(), json!(true))]);
                } else if let Some(k) = params.get("color_temp").and_then(Value::as_f64).filter(|_| matches!(m.kind, Kind::Color | Kind::Tunable)) {
                    pilot.insert("temp".into(), json!((k.round() as i64).clamp(m.kelvin.0, m.kelvin.1)));
                    pilot.insert("state".into(), json!(true));
                }
            }
            ("plug", "switch.relay", "set") => {
                pilot.insert("state".into(), json!(params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()))?));
            }
            ("fan", "fan", "set") => {
                if let Some(on) = params.get("on").and_then(Value::as_bool) {
                    pilot.insert("fanState".into(), json!(i64::from(on)));
                }
                if let Some(s) = params.get("speed").and_then(Value::as_f64) {
                    let speeds = m.fan_speeds.max(1);
                    pilot.insert("fanSpeed".into(), json!(((s / 100.0 * speeds as f64).ceil() as i64).clamp(1, speeds)));
                    pilot.insert("fanState".into(), json!(1));
                }
                if let Some(d) = params.get("direction").and_then(Value::as_str) {
                    pilot.insert("fanRevrs".into(), json!(i64::from(d == "reverse")));
                }
            }
            ("scene", "generic.select", "set") => {
                let name = params.get("value").and_then(Value::as_str).unwrap_or_default();
                let id = SCENES.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(i, _)| *i).ok_or_else(|| Error::Invalid(format!("{name}: no such scene")))?;
                pilot.extend([("sceneId".into(), json!(id)), ("state".into(), json!(true))]);
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        if pilot.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        self.call("setPilot", Value::Object(pilot))?;
        host::changed();
        Ok(())
    }

    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        let reply = announced?.get("udp")?.get("reply")?.as_str()?;
        let bytes: Vec<u8> = (0..reply.len() / 2).filter_map(|i| u8::from_str_radix(reply.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
        let v: Value = serde_json::from_slice(&bytes).ok()?;
        let mac = v["result"]["mac"].as_str()?.to_lowercase();
        Some(Found { model: "WiZ".into(), device_id: Some(mac.clone()), mac: Some(mac), ..Found::default() })
    }
}

module!(Wiz);
