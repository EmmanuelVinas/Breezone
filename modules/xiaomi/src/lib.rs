//! Xiaomi (Mi Home) devices on the local network: plugs, lights, fans and air purifiers,
//! curtains, sensors on Wi-Fi. As `python-miio` and the `xiaomi_miio` integration of Home
//! Assistant: the miIO protocol, on UDP port 54321.
//!
//!   hello:   21 31 00 20 ff…ff (32 bytes)        → a header with the device id and its stamp
//!   message: 21 31 len 00000000 did stamp md5     + AES-128-CBC(JSON), PKCS#7
//!
//! The key is md5(token), the IV md5(key + token), the checksum md5(header[..16] + token + data).
//! The token comes from the Xiaomi account (`xiaomi_cloud`) or the form. The devices of the MIoT
//! generation say what they do in their specification (miot-spec.org): services of properties
//! read with `get_properties` and written with `set_properties` by (siid, piid). Each service this
//! module knows becomes a device: switch, light, fan, curtain, environment.

#[cfg(test)]
mod tests;

use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use breezone_module_sdk::{device, host, module, serde_json, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use md5::{Digest, Md5};
use serde_json::json;
use std::cell::{Cell, RefCell};

pub const PORT: u16 = 54321;
const ANSWER_MS: u32 = 2000;
const TRIES: usize = 3;
const SPEC: &str = "https://miot-spec.org/miot-spec-v2";
/// Properties asked at once: some devices refuse longer lists.
const BATCH: usize = 12;

pub fn hello() -> [u8; 32] {
    let mut h = [0xffu8; 32];
    h[..4].copy_from_slice(&[0x21, 0x31, 0x00, 0x20]);
    h
}

/// The device id and the stamp of a message.
pub fn header(p: &[u8]) -> Option<(u32, u32)> {
    if p.len() < 32 || p[..2] != [0x21, 0x31] {
        return None;
    }
    Some((u32::from_be_bytes(p[8..12].try_into().ok()?), u32::from_be_bytes(p[12..16].try_into().ok()?)))
}

fn md5(parts: &[&[u8]]) -> [u8; 16] {
    let mut h = Md5::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}

pub fn token_bytes(text: &str) -> Option<[u8; 16]> {
    let t = text.trim();
    if t.len() != 32 {
        return None;
    }
    let mut out = [0u8; 16];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(t.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

fn cipher(token: &[u8; 16]) -> ([u8; 16], [u8; 16]) {
    let key = md5(&[token]);
    (key, md5(&[&key, token]))
}

pub fn encrypt(token: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let (key, iv) = cipher(token);
    let mut buf = data.to_vec();
    buf.resize(data.len() + 16, 0);
    cbc::Encryptor::<aes::Aes128>::new(&key.into(), &iv.into()).encrypt_padded::<cbc::cipher::block_padding::Pkcs7>(&mut buf, data.len()).map(|c| c.to_vec()).unwrap_or_default()
}

pub fn decrypt(token: &[u8; 16], data: &[u8]) -> Option<Vec<u8>> {
    let (key, iv) = cipher(token);
    let mut buf = data.to_vec();
    cbc::Decryptor::<aes::Aes128>::new(&key.into(), &iv.into()).decrypt_padded::<cbc::cipher::block_padding::Pkcs7>(&mut buf).ok().map(<[u8]>::to_vec)
}

/// A message to the device (or from it: the bench of the tests answers with it).
pub fn packet(token: &[u8; 16], did: u32, stamp: u32, payload: &[u8]) -> Vec<u8> {
    let data = encrypt(token, payload);
    let mut p = Vec::with_capacity(32 + data.len());
    p.extend([0x21, 0x31]);
    p.extend(((32 + data.len()) as u16).to_be_bytes());
    p.extend([0u8; 4]);
    p.extend(did.to_be_bytes());
    p.extend(stamp.to_be_bytes());
    let sum = md5(&[&p[..16], token, &data]);
    p.extend(sum);
    p.extend(data);
    p
}

/// The JSON a message carries, when its checksum is the one of the token.
pub fn open_packet(token: &[u8; 16], p: &[u8]) -> Option<Value> {
    header(p)?;
    if p.len() <= 32 || md5(&[&p[..16], token, &p[32..]]) != p[16..32] {
        return None;
    }
    let clear = decrypt(token, &p[32..])?;
    let end = clear.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
    serde_json::from_slice(&clear[..end]).ok()
}

/// The short name of a type of the specification: "urn:miot-spec-v2:service:switch:…" → "switch".
pub fn short(urn: &str) -> &str {
    urn.split(':').nth(3).unwrap_or_default()
}

/// A property of the specification.
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub siid: i64,
    pub piid: i64,
    pub format: String,
    pub unit: Option<String>,
    pub range: Option<(f64, f64)>,
    /// The values it takes and what they mean ("Pause", "Natural Wind").
    pub values: Vec<(i64, String)>,
}

impl Prop {
    fn of(siid: i64, p: &Value) -> Option<Prop> {
        let range = p["value-range"].as_array().filter(|r| r.len() >= 2).and_then(|r| Some((r[0].as_f64()?, r[1].as_f64()?)));
        Some(Prop {
            siid,
            piid: p["iid"].as_i64()?,
            format: p["format"].as_str().unwrap_or_default().to_string(),
            unit: p["unit"].as_str().filter(|u| *u != "none").map(str::to_string),
            range,
            values: p["value-list"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| Some((v["value"].as_i64()?, v["description"].as_str().unwrap_or_default().to_string())))
                .collect(),
        })
    }

    fn key(&self) -> (i64, i64) {
        (self.siid, self.piid)
    }

    /// A value to write, in its format.
    fn value(&self, v: f64) -> Value {
        match self.format.as_str() {
            "bool" => json!(v != 0.0),
            "float" => json!(v),
            _ => json!(v.round() as i64),
        }
    }

    /// The value meaning `text` (its description, whatever the case).
    fn meaning(&self, words: &[&str]) -> Option<i64> {
        self.values.iter().find(|(_, d)| words.iter().any(|w| d.to_lowercase().contains(w))).map(|(v, _)| *v)
    }

    /// A percentage of its range, and back.
    fn percent(&self, v: f64) -> Option<i64> {
        if !self.values.is_empty() {
            let mut levels: Vec<i64> = self.values.iter().map(|(v, _)| *v).collect();
            levels.sort_unstable();
            let at = levels.iter().position(|l| *l == v as i64)?;
            return Some((((at + 1) as f64 / levels.len() as f64) * 100.0).round() as i64);
        }
        let (lo, hi) = self.range?;
        if self.in_percent() {
            return Some(v.round().clamp(0.0, 100.0) as i64);
        }
        (hi > lo).then(|| (((v - lo) / (hi - lo)) * 100.0).round().clamp(0.0, 100.0) as i64)
    }

    fn of_percent(&self, p: i64) -> Option<f64> {
        let p = p.clamp(1, 100) as f64;
        if !self.values.is_empty() {
            let mut levels: Vec<i64> = self.values.iter().map(|(v, _)| *v).collect();
            levels.sort_unstable();
            let at = ((p / 100.0) * levels.len() as f64).ceil().max(1.0) as usize - 1;
            return levels.get(at).map(|l| *l as f64);
        }
        let (lo, hi) = self.range?;
        if self.in_percent() {
            return Some(p.max(lo));
        }
        Some((lo + (hi - lo) * p / 100.0).round().max(lo))
    }

    /// A range of 0 or 1 to 100: already a percentage.
    fn in_percent(&self) -> bool {
        self.range.is_some_and(|(lo, hi)| (0.0..=1.0).contains(&lo) && hi == 100.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Switch,
    Light,
    Fan,
    Cover,
    Environment,
    Pm25,
}

/// A device of the hardware: a service of its specification, and the properties used.
#[derive(Clone, Debug)]
pub struct Part {
    pub reference: String,
    pub kind: Kind,
    pub props: Vec<(&'static str, Prop)>,
}

impl Part {
    fn get(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|(n, _)| *n == name).map(|(_, p)| p)
    }
}

/// The devices a specification makes.
pub fn plan(spec: &Value) -> Vec<Part> {
    let mut parts = vec![];
    let mut env: Vec<(&'static str, Prop)> = vec![];
    let mut power: Option<Prop> = None;
    for s in spec["services"].as_array().into_iter().flatten() {
        let Some(siid) = s["iid"].as_i64() else { continue };
        let service = short(s["type"].as_str().unwrap_or_default());
        let props: Vec<(String, Prop)> =
            s["properties"].as_array().into_iter().flatten().filter_map(|p| Some((short(p["type"].as_str()?).to_string(), Prop::of(siid, p)?))).collect();
        let find = |name: &str| props.iter().find(|(n, _)| n == name).map(|(_, p)| p.clone());
        // A level by range is finer than one by list.
        let level = props.iter().filter(|(n, _)| n == "fan-level").map(|(_, p)| p.clone()).max_by_key(|p| p.range.is_some());
        if let Some(p) = find("electric-power").filter(|_| power.is_none()) {
            power = Some(p);
        }
        let wanted = |pairs: &[(&'static str, Option<Prop>)]| -> Vec<(&'static str, Prop)> { pairs.iter().filter_map(|(n, p)| Some((*n, p.clone()?))).collect() };
        match service {
            "switch" | "outlet" if find("on").is_some() => parts.push(Part { reference: format!("switch{siid}"), kind: Kind::Switch, props: wanted(&[("on", find("on"))]) }),
            "light" if find("on").is_some() => parts.push(Part {
                reference: format!("light{siid}"),
                kind: Kind::Light,
                props: wanted(&[
                    ("on", find("on")),
                    ("brightness", find("brightness")),
                    ("color", find("color")),
                    ("color_temp", find("color-temperature").filter(|p| p.unit.as_deref() == Some("kelvin"))),
                ]),
            }),
            "fan" | "air-purifier" | "air-fresh" | "ceiling-fan" if find("on").is_some() => parts.push(Part {
                reference: format!("fan{siid}"),
                kind: Kind::Fan,
                props: wanted(&[("on", find("on")), ("speed", level), ("preset", find("mode").filter(|p| !p.values.is_empty())), ("oscillating", find("horizontal-swing"))]),
            }),
            "curtain" | "window-opener" if find("target-position").is_some() || find("current-position").is_some() => parts.push(Part {
                reference: format!("cover{siid}"),
                kind: Kind::Cover,
                props: wanted(&[("position", find("current-position")), ("target", find("target-position")), ("motor", find("motor-control")), ("status", find("status"))]),
            }),
            "environment" | "temperature-humidity-sensor" | "air-monitor" | "illumination-sensor" => {
                for (name, ours) in
                    [("temperature", "temperature"), ("relative-humidity", "humidity"), ("co2-density", "co2"), ("illumination", "illuminance"), ("pm2.5-density", "pm25")]
                {
                    if let Some(p) = find(name).filter(|_| !env.iter().any(|(n, _)| *n == ours)) {
                        env.push((ours, p));
                    }
                }
            }
            "battery" => {
                if let Some(p) = find("battery-level") {
                    env.push(("battery", p));
                }
            }
            _ => {}
        }
    }
    if let (Some(p), Some(first)) = (power, parts.iter_mut().find(|p| p.kind == Kind::Switch)) {
        first.props.push(("power", p));
    }
    let pm25 = env.iter().position(|(n, _)| *n == "pm25").map(|i| env.remove(i));
    if env.iter().any(|(n, _)| *n != "battery") {
        parts.push(Part { reference: "environment".into(), kind: Kind::Environment, props: env });
    }
    if let Some(p) = pm25 {
        parts.push(Part { reference: "pm25".into(), kind: Kind::Pm25, props: vec![p] });
    }
    parts
}

fn hex_color(v: i64) -> String {
    format!("#{:06x}", v & 0xff_ffff)
}

fn rgb(text: &str) -> Option<i64> {
    i64::from_str_radix(text.trim_start_matches('#'), 16).ok().filter(|_| text.trim_start_matches('#').len() == 6)
}

/// The state of a device from the values read, by (siid, piid).
pub fn state_of(part: &Part, values: &std::collections::HashMap<(i64, i64), Value>) -> State {
    let mut s = State::new();
    let read = |name: &str| part.get(name).and_then(|p| values.get(&p.key()).map(|v| (p, v)));
    let num = |name: &str| read(name).and_then(|(p, v)| Some((p, v.as_f64().or_else(|| v.as_bool().map(f64::from))?)));
    if let Some((_, on)) = read("on") {
        s.insert("on".into(), json!(on.as_bool().unwrap_or(on.as_i64() == Some(1))));
    }
    match part.kind {
        Kind::Switch => {
            if let Some((_, w)) = num("power") {
                s.insert("power".into(), json!((w * 10.0).round() / 10.0));
            }
        }
        Kind::Light => {
            if let Some(b) = num("brightness").and_then(|(p, v)| p.percent(v)) {
                s.insert("brightness".into(), json!(b.max(1)));
            }
            if let Some((p, k)) = num("color_temp") {
                s.insert("color_temp".into(), json!(k as i64));
                if let Some((lo, hi)) = p.range {
                    s.insert("color_temp_min".into(), json!(lo as i64));
                    s.insert("color_temp_max".into(), json!(hi as i64));
                }
            }
            if let Some((_, c)) = num("color") {
                s.insert("color".into(), json!(hex_color(c as i64)));
            }
        }
        Kind::Fan => {
            if let Some(speed) = num("speed").and_then(|(p, v)| p.percent(v)) {
                s.insert("speed".into(), json!(speed));
            }
            if let Some(p) = part.get("preset") {
                s.insert("presets".into(), json!(p.values.iter().map(|(_, d)| d.clone()).collect::<Vec<_>>()));
                if let Some((_, v)) = num("preset") {
                    if let Some((_, d)) = p.values.iter().find(|(x, _)| *x == v as i64) {
                        s.insert("preset".into(), json!(d));
                    }
                }
            }
            if let Some((_, o)) = num("oscillating") {
                s.insert("oscillating".into(), json!(o != 0.0));
            }
        }
        Kind::Cover => {
            let position = num("position").or_else(|| num("target")).map(|(_, v)| v.round().clamp(0.0, 100.0) as i64);
            if let Some(p) = position {
                s.insert("position".into(), json!(p));
            }
            if let Some((_, t)) = num("target") {
                s.insert("target".into(), json!(t.round().clamp(0.0, 100.0) as i64));
            }
            let status = num("status").and_then(|(p, v)| p.values.iter().find(|(x, _)| *x == v as i64).map(|(_, d)| d.to_lowercase()));
            let moving = match status.as_deref() {
                Some(d) if d.contains("open") => "opening",
                Some(d) if d.contains("clos") => "closing",
                _ => "stopped",
            };
            s.insert("moving".into(), json!(moving));
            s.insert("stoppable".into(), json!(part.get("motor").and_then(|m| m.meaning(&["pause", "stop"])).is_some()));
        }
        Kind::Environment => {
            for name in ["temperature", "humidity", "co2", "illuminance", "battery"] {
                if let Some((_, v)) = num(name) {
                    s.insert(name.into(), json!((v * 10.0).round() / 10.0));
                }
            }
        }
        Kind::Pm25 => {
            if let Some((_, v)) = num("pm25") {
                s.insert("value".into(), json!(v));
                s.insert("unit".into(), json!("µg/m³"));
            }
        }
    }
    s
}

/// What to write for an action: (property, value).
pub fn writes(part: &Part, trait_name: &str, action: &str, params: &State) -> Result<Vec<(Prop, Value)>> {
    let p = |name: &str| part.get(name).cloned();
    let mut out = vec![];
    let num = |k: &str| params.get(k).and_then(Value::as_f64);
    let on = params.get("on").and_then(Value::as_bool);
    match (&part.kind, trait_name, action) {
        (Kind::Switch, "switch.relay", "set") => {
            let on = on.ok_or_else(|| Error::Invalid("on is required".into()))?;
            out.push((p("on").ok_or_else(|| Error::Unsupported("on".into()))?, json!(on)));
        }
        (Kind::Light, "light", "set") | (Kind::Fan, "fan", "set") => {
            if let (Some(prop), Some(b)) = (p("brightness"), num("brightness")) {
                if let Some(v) = prop.of_percent(b as i64) {
                    out.push((prop.clone(), prop.value(v)));
                }
            }
            if let (Some(prop), Some(c)) = (p("color"), params.get("color").and_then(Value::as_str).and_then(rgb)) {
                out.push((prop, json!(c)));
            } else if let (Some(prop), Some(k)) = (p("color_temp"), num("color_temp")) {
                let (lo, hi) = prop.range.unwrap_or((1700.0, 6500.0));
                out.push((prop.clone(), prop.value(k.clamp(lo, hi))));
            }
            if let (Some(prop), Some(speed)) = (p("speed"), num("speed")) {
                if let Some(v) = prop.of_percent(speed as i64) {
                    out.push((prop.clone(), prop.value(v)));
                }
            }
            if let (Some(prop), Some(name)) = (p("preset"), params.get("preset").and_then(Value::as_str)) {
                let v = prop.values.iter().find(|(_, d)| d.eq_ignore_ascii_case(name)).map(|(v, _)| *v).ok_or_else(|| Error::Invalid(format!("unknown preset « {name} »")))?;
                out.push((prop, json!(v)));
            }
            if let (Some(prop), Some(o)) = (p("oscillating"), params.get("oscillating").and_then(Value::as_bool)) {
                out.push((prop, json!(o)));
            }
            // Something set turns the device on, unless it is turned off.
            match on {
                Some(false) => out = vec![(p("on").ok_or_else(|| Error::Unsupported("on".into()))?, json!(false))],
                Some(true) => out.insert(0, (p("on").ok_or_else(|| Error::Unsupported("on".into()))?, json!(true))),
                None if !out.is_empty() => {
                    if let Some(prop) = p("on") {
                        out.insert(0, (prop, json!(true)));
                    }
                }
                None => {}
            }
        }
        (Kind::Cover, "cover.position", "set") => {
            let pos = num("position").ok_or_else(|| Error::Invalid("position is required".into()))?;
            let prop = p("target").ok_or_else(|| Error::Unsupported("this curtain cannot be set to a position".into()))?;
            out.push((prop.clone(), prop.value(pos.clamp(0.0, 100.0))));
        }
        (Kind::Cover, "cover.position", "stop") => {
            let motor = p("motor").ok_or_else(|| Error::Unsupported("this curtain cannot be stopped".into()))?;
            let v = motor.meaning(&["pause", "stop"]).ok_or_else(|| Error::Unsupported("this curtain cannot be stopped".into()))?;
            out.push((motor, json!(v)));
        }
        _ => return Err(Error::Unsupported(format!("{}: {trait_name}.{action}", part.reference))),
    }
    Ok(out)
}

/// What the device said of itself, once.
#[derive(Clone, Debug)]
struct Info {
    did: u32,
    model: String,
    firmware: Option<String>,
    mac: Option<String>,
}

pub struct Xiaomi {
    host: String,
    token: Option<String>,
    device_id: Option<String>,
    next_id: Cell<u32>,
    /// The id the device gave in its last hello.
    did: Cell<u32>,
    info: RefCell<Option<Info>>,
    parts: RefCell<Option<(String, Vec<Part>)>>,
}

impl Xiaomi {
    /// The device of the account with this id: its name, model, token, specification.
    fn of_account(did: u32) -> Option<Value> {
        let account = host::account("xiaomi_cloud").ok()?;
        let d = account["devices"].get(did.to_string())?.clone();
        Some(d)
    }

    fn token(&self, did: u32) -> Result<[u8; 16]> {
        let text = self.token.clone().or_else(|| Self::of_account(did).and_then(|d| d["token"].as_str().map(str::to_string)));
        let text = text.ok_or_else(|| Error::Invalid("reliez le compte Xiaomi dans Réglages › Comptes et services, ou donnez le jeton de l'appareil".into()))?;
        token_bytes(&text).ok_or_else(|| Error::Invalid("le jeton d'un appareil Xiaomi a 32 caractères hexadécimaux".into()))
    }

    /// A call of the device: its `result`.
    pub fn call(&self, method: &str, params: Value) -> Result<Value> {
        let sub = host::udp(&format!("udp://{}:{PORT}", self.host))?;
        let answer = self.call_on(sub, method, params);
        host::unsubscribe(sub);
        answer
    }

    fn call_on(&self, sub: u32, method: &str, params: Value) -> Result<Value> {
        let said = (0..TRIES).find_map(|_| {
            host::send(sub, &hello()).ok()?;
            std::iter::from_fn(|| host::receive(sub, ANSWER_MS).ok()).find_map(|r| header(&r))
        });
        let (did, stamp) = said.ok_or_else(|| Error::Unreachable(format!("no Xiaomi device answers at {}", self.host)))?;
        if let Some(expected) = &self.device_id {
            if *expected != did.to_string() {
                return Err(Error::Unreachable(format!("another Xiaomi device answers at {} than the one added: its address changed", self.host)));
            }
        }
        self.did.set(did);
        let token = self.token(did)?;
        let id = self.next_id.get().wrapping_add(1).max(1);
        self.next_id.set(id);
        let message = json!({"id": id, "method": method, "params": params}).to_string();
        let p = packet(&token, did, stamp.wrapping_add(1), message.as_bytes());
        for _ in 0..TRIES {
            host::send(sub, &p)?;
            while let Ok(r) = host::receive(sub, ANSWER_MS) {
                if r.len() <= 32 {
                    continue;
                }
                let Some(v) = open_packet(&token, &r) else {
                    return Err(Error::Invalid(
                        "l'appareil Xiaomi refuse le jeton : il a été réinitialisé ou relié à un autre compte ; connectez à nouveau le compte Xiaomi".into(),
                    ));
                };
                if v["id"].as_u64() != Some(id as u64) {
                    continue;
                }
                if let Some(e) = v.get("error").filter(|e| !e.is_null()) {
                    return Err(Error::Unsupported(format!("Xiaomi {method}: {}", e["message"].as_str().map(str::to_string).unwrap_or_else(|| e.to_string()))));
                }
                return Ok(v["result"].clone());
            }
        }
        Err(Error::Unreachable(format!("the Xiaomi device at {} does not answer", self.host)))
    }

    fn info(&self) -> Result<Info> {
        if let Some(i) = self.info.borrow().clone() {
            return Ok(i);
        }
        let r = self.call("miIO.info", json!([]))?;
        let info = Info {
            did: self.did.get(),
            model: r["model"].as_str().unwrap_or_default().to_string(),
            firmware: r["fw_ver"].as_str().map(str::to_string),
            mac: r["mac"].as_str().map(str::to_lowercase),
        };
        *self.info.borrow_mut() = Some(info.clone());
        Ok(info)
    }

    /// The urn of the model's specification: the account's, else the one miot-spec.org lists last.
    fn urn(&self, info: &Info) -> Result<String> {
        if let Some(u) = Self::of_account(info.did).and_then(|d| d["spec_type"].as_str().filter(|u| u.starts_with("urn:")).map(str::to_string)) {
            return Ok(u);
        }
        let key = format!("urn:{}", info.model);
        if let Some(u) = host::store_get(&key).and_then(|b| String::from_utf8(b).ok()) {
            return Ok(u);
        }
        let (status, list) = host::get_json(&format!("{SPEC}/instances?status=released"), 20_000)?;
        if status != 200 {
            return Err(Error::Unreachable(format!("miot-spec.org: HTTP {status}")));
        }
        let urn = list["instances"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["model"] == json!(info.model))
            .max_by_key(|i| i["version"].as_i64().unwrap_or(0))
            .and_then(|i| i["type"].as_str().map(str::to_string))
            .ok_or_else(|| Error::Unsupported(format!("{}: an older Xiaomi device without a MIoT specification, not handled", info.model)))?;
        host::store_set(&key, Some(urn.as_bytes()));
        Ok(urn)
    }

    fn spec(&self, urn: &str) -> Result<Value> {
        let key = format!("spec:{urn}");
        if let Some(v) = host::store_get(&key).and_then(|b| serde_json::from_slice(&b).ok()) {
            return Ok(v);
        }
        let (status, v) = host::get_json(&format!("{SPEC}/instance?type={urn}"), 20_000)?;
        if status != 200 || !v["services"].is_array() {
            return Err(Error::Unreachable(format!("miot-spec.org: no specification for {urn}")));
        }
        let text = v.to_string();
        if text.len() < 60_000 {
            host::store_set(&key, Some(text.as_bytes()));
        }
        Ok(v)
    }

    fn parts(&self) -> Result<(Info, String, Vec<Part>)> {
        let info = self.info()?;
        if let Some((urn, p)) = self.parts.borrow().clone() {
            return Ok((info, urn, p));
        }
        let urn = self.urn(&info)?;
        let parts = plan(&self.spec(&urn)?);
        *self.parts.borrow_mut() = Some((urn.clone(), parts.clone()));
        Ok((info, urn, parts))
    }

    fn read_values(&self, did: u32, props: &[Prop]) -> Result<std::collections::HashMap<(i64, i64), Value>> {
        let mut out = std::collections::HashMap::new();
        for chunk in props.chunks(BATCH) {
            let asked: Vec<Value> = chunk.iter().map(|p| json!({"did": did.to_string(), "siid": p.siid, "piid": p.piid})).collect();
            let got = self.call("get_properties", json!(asked))?;
            for v in got.as_array().into_iter().flatten().filter(|v| v["code"].as_i64().unwrap_or(0) == 0) {
                if let (Some(s), Some(p)) = (v["siid"].as_i64(), v["piid"].as_i64()) {
                    out.insert((s, p), v["value"].clone());
                }
            }
        }
        Ok(out)
    }
}

fn traits_of(part: &Part) -> (&'static str, Vec<&'static str>) {
    match part.kind {
        Kind::Switch if part.get("power").is_some() => ("plug", vec!["switch.relay@1", "energy.power@1"]),
        Kind::Switch => ("plug", vec!["switch.relay@1"]),
        Kind::Light => ("light", vec!["light@1"]),
        Kind::Fan => ("fan", vec!["fan@1"]),
        Kind::Cover => ("shutter", vec!["cover.position@1"]),
        Kind::Environment => ("sensor", vec!["environment.sensor@1"]),
        Kind::Pm25 => ("sensor", vec!["generic.sensor@1"]),
    }
}

impl Driver for Xiaomi {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address of the Xiaomi device is required".into()))?;
        let token = secret.as_ref().and_then(|s| s["token"].as_str()).or_else(|| config["token"].as_str()).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        if token.as_deref().is_some_and(|t| token_bytes(t).is_none()) {
            return Err(Error::Invalid("le jeton d'un appareil Xiaomi a 32 caractères hexadécimaux".into()));
        }
        let device_id = config["device_id"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string);
        let start = (host::now() % 10_000) as u32;
        Ok(Xiaomi { host: host.to_string(), token, device_id, next_id: Cell::new(start), did: Cell::new(0), info: RefCell::default(), parts: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let (info, _, parts) = self.parts()?;
        if parts.is_empty() {
            return Err(Error::Unsupported(format!("{}: nothing this module drives yet", info.model)));
        }
        let account = Self::of_account(info.did);
        let name = account.as_ref().and_then(|d| d["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string)).unwrap_or_else(|| format!("Xiaomi {}", info.model));
        let count = |k: &Kind| parts.iter().filter(|p| p.kind == *k).count();
        let mut seen: Vec<Kind> = vec![];
        let devices: Vec<DeviceInfo> = parts
            .iter()
            .map(|p| {
                let (kind, traits) = traits_of(p);
                let n = seen.iter().filter(|k| **k == p.kind).count();
                seen.push(p.kind.clone());
                let label = match p.kind {
                    Kind::Environment => format!("{name} – capteurs"),
                    Kind::Pm25 => format!("{name} – PM2,5"),
                    _ if count(&p.kind) > 1 => format!("{name} {}", n + 1),
                    _ => name.clone(),
                };
                device(p.reference.clone(), kind, &traits, label)
            })
            .collect();
        Ok(Described { model: format!("Xiaomi {}", info.model), firmware: info.firmware.clone(), identity: Some(info.did.to_string()), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (info, _, parts) = self.parts()?;
        let props: Vec<Prop> = parts.iter().flat_map(|p| p.props.iter().map(|(_, x)| x.clone())).filter(|p| p.format != "string").collect();
        let values = self.read_values(info.did, &props)?;
        Ok(parts.iter().map(|p| (p.reference.clone(), state_of(p, &values))).filter(|(_, s)| !s.is_empty()).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (info, _, parts) = self.parts()?;
        let part = parts.iter().find(|p| p.reference == reference).ok_or_else(|| Error::Unsupported(reference.to_string()))?;
        let w = writes(part, trait_name, action, params)?;
        if w.is_empty() {
            return Ok(());
        }
        let asked: Vec<Value> = w.iter().map(|(p, v)| json!({"did": info.did.to_string(), "siid": p.siid, "piid": p.piid, "value": v})).collect();
        let got = self.call("set_properties", json!(asked))?;
        if let Some(bad) = got.as_array().into_iter().flatten().find(|v| v["code"].as_i64().unwrap_or(0) < 0) {
            return Err(Error::Unsupported(format!("Xiaomi refuses to set {}.{}: code {}", bad["siid"], bad["piid"], bad["code"])));
        }
        host::changed();
        Ok(())
    }

    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        let reply = announced?.get("udp")?.get("reply")?.as_str()?;
        let bytes: Vec<u8> = (0..reply.len() / 2).filter_map(|i| u8::from_str_radix(reply.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
        let (did, _) = header(&bytes)?;
        if did == u32::MAX || did == 0 {
            return None;
        }
        let known = Self::of_account(did);
        let model = known.as_ref().and_then(|d| d["model"].as_str()).map(|m| format!("Xiaomi {m}")).unwrap_or_else(|| "Xiaomi".into());
        let note = match known.as_ref().and_then(|d| d["name"].as_str()) {
            Some(n) => Some(format!("« {n} »")),
            None => Some("le jeton vient du compte Xiaomi relié dans Réglages › Comptes et services".into()),
        };
        Some(Found { model, note, device_id: Some(did.to_string()), mac: known.as_ref().and_then(|d| d["mac"].as_str()).map(str::to_lowercase), ..Found::default() })
    }

    fn diagnostic(&self) -> Result<Value> {
        let (info, urn, parts) = self.parts()?;
        let parts: Vec<Value> =
            parts.iter().map(|p| json!({"reference": p.reference, "props": p.props.iter().map(|(n, x)| format!("{n}={}.{}", x.siid, x.piid)).collect::<Vec<_>>()})).collect();
        Ok(json!({"model": info.model, "firmware": info.firmware, "mac": info.mac, "did": info.did, "spec": urn, "devices": parts}))
    }
}

module!(Xiaomi);
