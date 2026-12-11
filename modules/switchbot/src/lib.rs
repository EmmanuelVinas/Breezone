//! SwitchBot through its official cloud API (v1.1), as the `switchbot_cloud` integration of Home
//! Assistant: the devices behind a SwitchBot hub, and those on Wi-Fi. The account is the token and
//! the secret the SwitchBot app gives (Profile › Preferences › About › Developer options).
//!
//!   GET  /v1.1/devices                       → {statusCode: 100, body: {deviceList: [{deviceId, deviceName, deviceType, enableCloudService}]}}
//!   GET  /v1.1/devices/{id}/status           → {statusCode: 100, body: {power, temperature, slidePosition…}}
//!   POST /v1.1/devices/{id}/commands         {command, parameter, commandType: "command"}
//!
//! Each call is signed: `sign` = base64(HMAC-SHA256(secret, token + t + nonce)), with `t` in ms.
//! SwitchBot allows 10 000 calls a day: the devices are read in turn, as often as that allows.

#[cfg(test)]
mod tests;

use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Result, Service, State, Value};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::cell::RefCell;
use std::collections::BTreeMap;

pub const API: &str = "https://api.switch-bot.com/v1.1";
/// The calls of a day kept for reading (the rest for the orders and the lists).
const READS_A_DAY: i64 = 8000;
const LEAST_EVERY_S: i64 = 60;

pub fn sign(token: &str, secret: &str, t: i64, nonce: &str) -> String {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret.as_bytes()).expect("any key");
    mac.update(format!("{token}{t}{nonce}").as_bytes());
    STANDARD.encode(mac.finalize().into_bytes())
}

fn nonce() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("random bytes");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The token and the secret of the account.
fn credentials() -> Result<(String, String)> {
    let a = host::account("switchbot").map_err(|_| Error::Invalid("connectez le compte SwitchBot dans Réglages › Comptes et services".into()))?;
    let field = |k: &str| a[k].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    match (field("token"), field("secret")) {
        (Some(t), Some(s)) => Ok((t, s)),
        _ => Err(Error::Invalid("le jeton et la clé secrète de l'appli SwitchBot sont requis".into())),
    }
}

/// A call of the API: its `body`.
pub fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let (token, secret) = credentials()?;
    let t = host::now() * 1000;
    let nonce = nonce();
    let sign = sign(&token, &secret, t, &nonce);
    let t_text = t.to_string();
    let headers =
        [("Authorization", token.as_str()), ("sign", sign.as_str()), ("t", t_text.as_str()), ("nonce", nonce.as_str()), ("Content-Type", "application/json; charset=utf8")];
    let text = body.map(Value::to_string);
    let a = host::request(method, &format!("{API}{path}"), &headers, text.as_deref().map(str::as_bytes), 15_000)
        .map_err(|_| Error::Unreachable("le cloud SwitchBot ne répond pas".into()))?;
    let v: Value = a.json().unwrap_or(Value::Null);
    if a.status == 401 || a.status == 403 {
        return Err(Error::Invalid("SwitchBot refuse le jeton ou la clé secrète (ou les 10 000 appels du jour sont passés)".into()));
    }
    if a.status == 429 {
        return Err(Error::Unreachable("SwitchBot : trop d'appels, réessayez plus tard".into()));
    }
    if !(200..300).contains(&a.status) {
        return Err(Error::Unreachable(format!("SwitchBot : HTTP {}", a.status)));
    }
    match v["statusCode"].as_i64().unwrap_or(0) {
        100 => Ok(v["body"].clone()),
        161 => Err(Error::Unreachable("l'appareil SwitchBot est hors ligne".into())),
        171 => Err(Error::Unreachable("le hub SwitchBot de cet appareil est hors ligne".into())),
        152 => Err(Error::Unreachable("SwitchBot ne connaît plus cet appareil".into())),
        151 | 160 => Err(Error::Unsupported(format!("SwitchBot : {}", v["message"].as_str().unwrap_or("commande non prise en charge")))),
        c => Err(Error::Unreachable(format!("SwitchBot : erreur {c} ({})", v["message"].as_str().unwrap_or_default()))),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bot,
    Plug,
    PlugPower,
    Curtain,
    RollerShade,
    Meter,
    Contact,
    Motion,
    Leak,
    Light,
    Lock,
}

/// What a type of SwitchBot is for Breezone.
pub fn kind_of(device_type: &str) -> Option<Kind> {
    Some(match device_type {
        "Bot" => Kind::Bot,
        "Plug" | "Plug Mini (JP)" => Kind::Plug,
        "Plug Mini (US)" | "Plug Mini (EU)" | "Relay Switch 1PM" => Kind::PlugPower,
        "Relay Switch 1" => Kind::Plug,
        "Curtain" | "Curtain3" | "Curtain 3" => Kind::Curtain,
        "Roller Shade" => Kind::RollerShade,
        "Meter" | "MeterPlus" | "Meter Plus" | "WoIOSensor" | "Outdoor Meter" | "Hub 2" | "Meter Pro" | "MeterPro" | "Meter Pro(CO2)" | "MeterPro(CO2)" => Kind::Meter,
        "Contact Sensor" => Kind::Contact,
        "Motion Sensor" => Kind::Motion,
        "Water Detector" | "Water Leak Detector" => Kind::Leak,
        "Color Bulb" | "Strip Light" | "Ceiling Light" | "Ceiling Light Pro" | "Floor Lamp" | "Strip Light 3" => Kind::Light,
        "Smart Lock" | "Smart Lock Pro" | "Smart Lock Lite" | "Smart Lock Ultra" => Kind::Lock,
        _ => return None,
    })
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub device_type: String,
    pub kind: Kind,
}

impl Item {
    pub fn info(&self) -> DeviceInfo {
        let (kind, traits): (&str, &[&str]) = match self.kind {
            Kind::Bot => ("switch", &["switch.relay@1"]),
            Kind::Plug => ("plug", &["switch.relay@1"]),
            Kind::PlugPower => ("plug", &["switch.relay@1", "energy.power@1"]),
            Kind::Curtain => ("curtain", &["cover.position@1"]),
            Kind::RollerShade => ("blind", &["cover.position@1"]),
            Kind::Meter => ("sensor", &["environment.sensor@1"]),
            Kind::Contact => ("sensor", &["sensor.contact@1"]),
            Kind::Motion => ("sensor", &["sensor.motion@1"]),
            Kind::Leak => ("sensor", &["sensor.leak@1"]),
            Kind::Light => ("light", &["light@1"]),
            Kind::Lock => ("lock", &["lock@1"]),
        };
        device(self.id.clone(), kind, traits, self.name.clone())
    }
}

fn on(v: &Value) -> Option<bool> {
    v.as_str().map(|p| p.eq_ignore_ascii_case("on"))
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

fn hex_of(rgb: &str) -> Option<String> {
    let parts: Vec<u8> = rgb.split(':').filter_map(|p| p.trim().parse().ok()).collect();
    (parts.len() == 3).then(|| format!("#{:02x}{:02x}{:02x}", parts[0], parts[1], parts[2]))
}

fn rgb_of(hex: &str) -> Option<String> {
    let h = hex.trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some(format!("{}:{}:{}", c(0)?, c(2)?, c(4)?))
}

/// The state of a device from its status.
pub fn state_of(kind: Kind, s: &Value) -> State {
    let mut out = State::new();
    let mut put = |k: &str, v: Value| {
        out.insert(k.to_string(), v);
    };
    let battery = number(&s["battery"]);
    match kind {
        Kind::Bot | Kind::Plug | Kind::PlugPower => {
            if let Some(o) = on(&s["power"]).or_else(|| on(&s["switchStatus"])) {
                put("on", json!(o));
            }
            if kind == Kind::PlugPower {
                // "weight": the power drawn now, in W (named so by SwitchBot).
                if let Some(w) = number(&s["weight"]).or_else(|| number(&s["power"])) {
                    put("power", json!((w * 10.0).round() / 10.0));
                }
                if let Some(v) = number(&s["voltage"]) {
                    put("voltage", json!(v));
                }
            }
        }
        Kind::Curtain | Kind::RollerShade => {
            // SwitchBot: 0 open, 100 closed; Breezone: the opening.
            if let Some(p) = number(&s["slidePosition"]) {
                put("position", json!(100 - p.round().clamp(0.0, 100.0) as i64));
            }
            put("moving", json!("stopped"));
            put("stoppable", json!(kind == Kind::Curtain));
        }
        Kind::Meter => {
            if let Some(t) = number(&s["temperature"]) {
                put("temperature", json!(t));
            }
            if let Some(h) = number(&s["humidity"]) {
                put("humidity", json!(h));
            }
            if let Some(c) = number(&s["CO2"]).or_else(|| number(&s["co2"])) {
                put("co2", json!(c));
            }
            if let Some(b) = battery {
                put("battery", json!(b));
            }
        }
        Kind::Contact => {
            if let Some(o) = s["openState"].as_str() {
                put("open", json!(o != "close"));
            }
            if let Some(b) = battery {
                put("battery", json!(b));
            }
        }
        Kind::Motion => {
            if let Some(m) = s["moveDetected"].as_bool() {
                put("motion", json!(m));
            }
            if let Some(b) = battery {
                put("battery", json!(b));
            }
        }
        Kind::Leak => {
            if let Some(l) = number(&s["status"]) {
                put("leak", json!(l == 1.0));
            }
            if let Some(b) = battery {
                put("battery", json!(b));
            }
        }
        Kind::Light => {
            if let Some(o) = on(&s["power"]) {
                put("on", json!(o));
            }
            if let Some(b) = number(&s["brightness"]) {
                put("brightness", json!(b.round() as i64));
            }
            if let Some(c) = s["color"].as_str().and_then(hex_of) {
                put("color", json!(c));
            }
            if let Some(k) = number(&s["colorTemperature"]).filter(|k| *k > 0.0) {
                put("color_temp", json!(k.round() as i64));
                put("color_temp_min", json!(2700));
                put("color_temp_max", json!(6500));
            }
        }
        Kind::Lock => {
            let state = s["lockState"].as_str().unwrap_or_default().to_lowercase();
            let status = match state.as_str() {
                "locked" | "lock" => "locked",
                "unlocked" | "unlock" => "unlocked",
                "jammed" => "jammed",
                _ => "",
            };
            if !status.is_empty() {
                put("locked", json!(status == "locked"));
                put("status", json!(status));
            }
            put("openable", json!(false));
            if let Some(b) = battery {
                put("battery", json!(b));
            }
        }
    }
    out
}

/// The command for an action: (command, parameter).
pub fn command_of(kind: Kind, trait_name: &str, action: &str, params: &State) -> Result<Vec<(String, Value)>> {
    let num = |k: &str| params.get(k).and_then(Value::as_f64);
    let c = |cmd: &str, p: Value| (cmd.to_string(), p);
    Ok(match (kind, trait_name, action) {
        (Kind::Bot | Kind::Plug | Kind::PlugPower, "switch.relay", "set") => {
            let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()))?;
            vec![c(if on { "turnOn" } else { "turnOff" }, json!("default"))]
        }
        (Kind::Curtain, "cover.position", "set") => {
            let p = num("position").ok_or_else(|| Error::Invalid("position is required".into()))?;
            vec![c("setPosition", json!(format!("0,ff,{}", 100 - p.round().clamp(0.0, 100.0) as i64)))]
        }
        (Kind::RollerShade, "cover.position", "set") => {
            let p = num("position").ok_or_else(|| Error::Invalid("position is required".into()))?;
            vec![c("setPosition", json!(100 - p.round().clamp(0.0, 100.0) as i64))]
        }
        (Kind::Curtain, "cover.position", "stop") => vec![c("pause", json!("default"))],
        (Kind::Light, "light", "set") => {
            let mut out = vec![];
            if params.get("on").and_then(Value::as_bool) == Some(false) {
                return Ok(vec![c("turnOff", json!("default"))]);
            }
            if params.get("on").and_then(Value::as_bool) == Some(true) {
                out.push(c("turnOn", json!("default")));
            }
            if let Some(b) = num("brightness") {
                out.push(c("setBrightness", json!(b.round().clamp(1.0, 100.0) as i64)));
            }
            if let Some(rgb) = params.get("color").and_then(Value::as_str).and_then(rgb_of) {
                out.push(c("setColor", json!(rgb)));
            } else if let Some(k) = num("color_temp") {
                out.push(c("setColorTemperature", json!(k.round().clamp(2700.0, 6500.0) as i64)));
            }
            out
        }
        (Kind::Lock, "lock", "set") => {
            let locked = params.get("locked").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("locked is required".into()))?;
            vec![c(if locked { "lock" } else { "unlock" }, json!("default"))]
        }
        _ => return Err(Error::Unsupported(format!("{trait_name}.{action}"))),
    })
}

pub struct SwitchBot {
    items: RefCell<Vec<Item>>,
    /// The last state of each device, and when it was read.
    states: RefCell<BTreeMap<String, (State, i64)>>,
}

impl SwitchBot {
    fn list() -> Result<(Vec<Item>, Vec<String>)> {
        let body = call("GET", "/devices", None)?;
        let mut items = vec![];
        let mut others = vec![];
        for d in body["deviceList"].as_array().into_iter().flatten() {
            let (Some(id), Some(t)) = (d["deviceId"].as_str(), d["deviceType"].as_str()) else { continue };
            let name = d["deviceName"].as_str().filter(|n| !n.is_empty()).unwrap_or(t).to_string();
            match kind_of(t) {
                // A device without the cloud service turned on in the app does not answer.
                Some(kind) if d["enableCloudService"].as_bool() != Some(false) => items.push(Item { id: id.to_string(), name, device_type: t.to_string(), kind }),
                Some(_) => others.push(format!("{name} (service cloud désactivé dans l'appli)")),
                None if t == "Hub" || t.starts_with("Hub") => {}
                None => others.push(format!("{name} ({t})")),
            }
        }
        Ok((items, others))
    }

    /// How often each device is read, within the calls of a day.
    pub fn every_s(count: usize) -> i64 {
        (86_400 * count as i64 / READS_A_DAY).max(LEAST_EVERY_S)
    }
}

impl Driver for SwitchBot {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(SwitchBot { items: RefCell::default(), states: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let (items, _) = Self::list()?;
        let devices = items.iter().map(Item::info).collect();
        *self.items.borrow_mut() = items;
        Ok(Described { model: "SwitchBot".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        if self.items.borrow().is_empty() {
            self.describe()?;
        }
        let items = self.items.borrow().clone();
        let every = Self::every_s(items.len());
        let now = host::now();
        let mut failed = None;
        for item in &items {
            let due = self.states.borrow().get(&item.id).is_none_or(|(_, at)| now - at >= every);
            if !due {
                continue;
            }
            match call("GET", &format!("/devices/{}/status", item.id), None) {
                Ok(body) => {
                    self.states.borrow_mut().insert(item.id.clone(), (state_of(item.kind, &body), now));
                }
                Err(e @ Error::Invalid(_)) => return Err(e),
                Err(e) => {
                    host::log("info", &format!("{} {}: {e:?}", item.device_type, item.id));
                    failed = Some(e);
                }
            }
        }
        let states = self.states.borrow();
        if states.is_empty() {
            if let Some(e) = failed {
                return Err(e);
            }
        }
        Ok(items.iter().filter_map(|i| states.get(&i.id).map(|(s, _)| (i.id.clone(), s.clone()))).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let kind = self.items.borrow().iter().find(|i| i.id == reference).map(|i| i.kind).ok_or_else(|| Error::Unsupported(reference.to_string()))?;
        for (command, parameter) in command_of(kind, trait_name, action, params)? {
            call("POST", &format!("/devices/{reference}/commands"), Some(&json!({"command": command, "parameter": parameter, "commandType": "command"})))?;
        }
        // Read again at the next read.
        self.states.borrow_mut().remove(reference);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let items: Vec<Value> = self.items.borrow().iter().map(|i| json!({"type": i.device_type, "kind": format!("{:?}", i.kind)})).collect();
        Ok(json!({"devices": items, "every_s": Self::every_s(items.len())}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let (items, others) = SwitchBot::list()?;
        let names: Vec<Value> = items.iter().map(|i| json!(i.name)).collect();
        host::account_update(&json!({"shown": {"devices": names, "not_handled": others}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: SwitchBot, service: Account);
