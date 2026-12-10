//! Meross devices on the local network: plugs (with their power), power strips, switches, lights,
//! roller shutters and garage door openers. As the `meross_lan` integration of Home Assistant: one
//! HTTP route, `POST http://<device>/config`, with a JSON message
//!
//!   {"header": {messageId, namespace, method, payloadVersion: 1, from, triggerSrc, timestamp,
//!               timestampMs: 0, sign: md5(messageId + key + timestamp)}, "payload": {…}}
//!
//! signed with the key of the Meross account the device is bound to (`meross_cloud` gives it, or
//! the form). The devices that list `Appliance.Encrypt.ECDHE` among their abilities take it
//! encrypted: AES-256-CBC, IV "0000000000000000", zero padding, base64, with the key
//! md5(uuid[3..22] + key[1..9] + mac + key[10..28]) as text. `Appliance.System.All` and
//! `Appliance.System.Ability` are always answered in clear: they tell which.

#[cfg(test)]
mod tests;

use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{device, host, module, serde_json, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use md5::{Digest, Md5};
use serde_json::json;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5000;
const PROBE_MS: u32 = 1500;
const IV: &[u8; 16] = b"0000000000000000";
const FROM: &str = "Breezone";
/// Meross lights: their white from 1 (warm) to 100 (cold).
const KELVIN: (i64, i64) = (2700, 6500);

pub fn md5_hex(text: &str) -> String {
    Md5::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn message_id() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("random bytes");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A message to a device, signed with `key`.
pub fn message(namespace: &str, method: &str, payload: Value, key: &str, now: i64) -> Value {
    let id = message_id();
    json!({
        "header": {
            "messageId": id, "namespace": namespace, "method": method, "payloadVersion": 1,
            "from": FROM, "triggerSrc": FROM, "timestamp": now, "timestampMs": 0,
            "sign": md5_hex(&format!("{id}{key}{now}")),
        },
        "payload": payload,
    })
}

/// The key of the encryption of a device.
pub fn cipher_key(uuid: &str, key: &str, mac: &str) -> Option<[u8; 32]> {
    let text = md5_hex(&format!("{}{}{}{}", uuid.get(3..22)?, key.get(1..9)?, mac, key.get(10..28)?));
    text.as_bytes().try_into().ok()
}

pub fn encrypt(key: &[u8; 32], text: &str) -> String {
    let mut buf = text.as_bytes().to_vec();
    // As the app: 1 to 16 zero bytes, a whole block when the text fills its last one.
    buf.resize(buf.len() + 16 - buf.len() % 16, 0);
    let len = buf.len();
    let out =
        cbc::Encryptor::<aes::Aes256>::new(key.into(), IV.into()).encrypt_padded::<cbc::cipher::block_padding::NoPadding>(&mut buf, len).map(|c| c.to_vec()).unwrap_or_default();
    STANDARD.encode(out)
}

pub fn decrypt(key: &[u8; 32], data: &[u8]) -> Option<String> {
    let text: Vec<u8> = data.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut buf = STANDARD.decode(text).ok()?;
    if buf.is_empty() || buf.len() % 16 != 0 {
        return None;
    }
    let plain = cbc::Decryptor::<aes::Aes256>::new(key.into(), IV.into()).decrypt_padded::<cbc::cipher::block_padding::NoPadding>(&mut buf).ok()?;
    let end = plain.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
    String::from_utf8(plain[..end].to_vec()).ok()
}

/// What a device says of itself (`Appliance.System.All` and `Appliance.System.Ability`).
#[derive(Clone, Debug, Default)]
pub struct Info {
    pub uuid: String,
    pub mac: String,
    pub kind: String,
    pub firmware: Option<String>,
    pub abilities: serde_json::Map<String, Value>,
}

impl Info {
    pub fn has(&self, namespace: &str) -> bool {
        self.abilities.contains_key(namespace)
    }

    pub fn encrypted(&self) -> bool {
        self.has("Appliance.Encrypt.ECDHE")
    }

    fn model(&self) -> String {
        format!("Meross {}", self.kind.to_uppercase())
    }
}

/// The channels of the relays in the digest of `Appliance.System.All`: (channel, on).
pub fn toggles(all: &Value) -> Vec<(i64, bool)> {
    let one = |t: &Value| Some((t["channel"].as_i64().unwrap_or(0), t["onoff"].as_i64()? != 0));
    match &all["digest"]["togglex"] {
        Value::Array(list) => list.iter().filter_map(one).collect(),
        Value::Object(_) => one(&all["digest"]["togglex"]).into_iter().collect(),
        // Older devices (Appliance.Control.Toggle): one relay.
        _ => all["control"]["toggle"]["onoff"].as_i64().map(|o| vec![(0, o != 0)]).unwrap_or_default(),
    }
}

/// The garage doors of the digest: (channel, open).
pub fn garage_doors(all: &Value) -> Vec<(i64, bool)> {
    all["digest"]["garageDoor"].as_array().into_iter().flatten().filter_map(|g| Some((g["channel"].as_i64().unwrap_or(0), g["open"].as_i64()? != 0))).collect()
}

fn hex(rgb: i64) -> String {
    format!("#{:06x}", rgb.clamp(0, 0xFF_FFFF))
}

fn rgb(color: &str) -> Option<i64> {
    let c = color.trim_start_matches('#');
    (c.len() == 6).then(|| i64::from_str_radix(c, 16).ok()).flatten()
}

pub fn kelvin(native: i64) -> i64 {
    KELVIN.0 + (native.clamp(1, 100) - 1) * (KELVIN.1 - KELVIN.0) / 99
}

pub fn native(kelvin: i64) -> i64 {
    (1 + ((kelvin.clamp(KELVIN.0, KELVIN.1) - KELVIN.0) * 99 + (KELVIN.1 - KELVIN.0) / 2) / (KELVIN.1 - KELVIN.0)).clamp(1, 100)
}

/// The state of a light, from the digest (`light`) and its relay.
pub fn light_state(light: &Value, on: Option<bool>) -> State {
    let mut s = State::new();
    let capacity = light["capacity"].as_i64().unwrap_or(4);
    if let Some(on) = on.or_else(|| light["onoff"].as_i64().map(|o| o != 0)) {
        s.insert("on".into(), json!(on));
    }
    if let Some(l) = light["luminance"].as_i64() {
        s.insert("brightness".into(), json!(l.clamp(0, 100)));
    }
    if capacity & 1 != 0 {
        if let Some(c) = light["rgb"].as_i64() {
            s.insert("color".into(), json!(hex(c)));
            s.insert("mode".into(), json!("color"));
        }
    } else if capacity & 2 != 0 {
        if let Some(t) = light["temperature"].as_i64() {
            s.insert("color_temp".into(), json!(kelvin(t)));
            s.insert("mode".into(), json!("white"));
        }
    }
    s
}

pub struct Meross {
    host: String,
    key: Option<String>,
    device_id: Option<String>,
    info: RefCell<Option<Info>>,
}

impl Meross {
    /// The key: the form's, else the Meross account's.
    fn key(&self) -> Result<String> {
        if let Some(k) = &self.key {
            return Ok(k.clone());
        }
        let account =
            host::account("meross_cloud").map_err(|_| Error::Invalid("reliez le compte Meross dans Réglages › Comptes et services, ou donnez la clé de l'appareil".into()))?;
        account["key"]
            .as_str()
            .filter(|k| !k.is_empty())
            .map(str::to_string)
            .ok_or_else(|| Error::Invalid("reliez le compte Meross dans Réglages › Comptes et services, ou donnez la clé de l'appareil".into()))
    }

    /// The name the Meross app gives the device, and those of its channels.
    fn names(&self, uuid: &str) -> (Option<String>, Vec<String>) {
        let Ok(account) = host::account("meross_cloud") else { return (None, vec![]) };
        let d = &account["devices"][uuid];
        let name = d["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string);
        let channels = d["channels"].as_array().into_iter().flatten().map(|c| c.as_str().unwrap_or_default().to_string()).collect();
        (name, channels)
    }

    /// A call: the payload of the answer.
    fn call_with(&self, namespace: &str, method: &str, payload: Value, encrypt_with: Option<[u8; 32]>, timeout: u32) -> Result<Value> {
        let key = self.key()?;
        let text = message(namespace, method, payload, &key, host::now()).to_string();
        let url = format!("http://{}/config", self.host);
        let a = match encrypt_with {
            Some(k) => host::request("POST", &url, &[("Content-Type", "application/octet-stream")], Some(encrypt(&k, &text).as_bytes()), timeout),
            None => host::request("POST", &url, &[("Content-Type", "application/json")], Some(text.as_bytes()), timeout),
        }
        .map_err(|_| Error::Unreachable(format!("the Meross device at {} does not answer", self.host)))?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("Meross {namespace}: HTTP {}", a.status)));
        }
        let body = match encrypt_with {
            Some(k) => decrypt(&k, &a.body).ok_or_else(|| Error::Unreachable("Meross: an answer that does not decrypt".into()))?,
            None => String::from_utf8_lossy(&a.body).into_owned(),
        };
        let v: Value = serde_json::from_str(body.trim_end_matches('\0')).map_err(|_| Error::Unreachable("Meross: an answer that is not JSON".into()))?;
        let error = &v["payload"]["error"];
        if v["header"]["method"] == "ERROR" || error.is_object() {
            return Err(match error["code"].as_i64() {
                Some(5000) => Error::Invalid("l'appareil Meross refuse la clé : il est relié à un autre compte Meross, ou la clé donnée est fausse".into()),
                code => Error::Unsupported(format!("Meross {namespace}: error {}", code.map(|c| c.to_string()).unwrap_or_else(|| error.to_string()))),
            });
        }
        Ok(v["payload"].clone())
    }

    fn info(&self) -> Result<Info> {
        if let Some(i) = self.info.borrow().clone() {
            return Ok(i);
        }
        let all = self.call_with("Appliance.System.All", "GET", json!({}), None, TIMEOUT_MS)?;
        let ability = self.call_with("Appliance.System.Ability", "GET", json!({}), None, TIMEOUT_MS)?;
        let hw = &all["all"]["system"]["hardware"];
        let info = Info {
            uuid: hw["uuid"].as_str().unwrap_or_default().to_string(),
            mac: hw["macAddress"].as_str().unwrap_or_default().to_string(),
            kind: hw["type"].as_str().unwrap_or("meross").to_string(),
            firmware: all["all"]["system"]["firmware"]["version"].as_str().map(str::to_string),
            abilities: ability["ability"].as_object().cloned().unwrap_or_default(),
        };
        if self.device_id.as_ref().is_some_and(|id| !id.eq_ignore_ascii_case(&info.uuid)) {
            return Err(Error::Unreachable(format!("another device answers at {} than the Meross added: its address changed", self.host)));
        }
        *self.info.borrow_mut() = Some(info.clone());
        Ok(info)
    }

    /// A call, encrypted when the device asks for it.
    fn call(&self, namespace: &str, method: &str, payload: Value) -> Result<Value> {
        let info = self.info()?;
        let cipher = if info.encrypted() {
            Some(cipher_key(&info.uuid, &self.key()?, &info.mac).ok_or_else(|| Error::Unsupported("Meross: no key of encryption for this device".into()))?)
        } else {
            None
        };
        let answer = self.call_with(namespace, method, payload, cipher, TIMEOUT_MS);
        if matches!(answer, Err(Error::Unreachable(_))) {
            // Asked again from the start next time (a device that came back, or another firmware).
            *self.info.borrow_mut() = None;
        }
        answer
    }

    fn all(&self) -> Result<Value> {
        Ok(self.call("Appliance.System.All", "GET", json!({}))?["all"].clone())
    }

    /// The light, when the device is one: it is the device of channel 0.
    fn is_light(info: &Info) -> bool {
        info.has("Appliance.Control.Light")
    }

    fn devices(&self, info: &Info, all: &Value) -> Vec<DeviceInfo> {
        let (name, channels) = self.names(&info.uuid);
        let name = name.unwrap_or_else(|| info.model());
        let channel_name = |c: i64| match channels.get(c as usize).filter(|n| !n.is_empty()) {
            Some(n) => n.clone(),
            None if c == 0 => name.clone(),
            None => format!("{name} {c}"),
        };
        let mut out = vec![];
        if Self::is_light(info) {
            out.push(device("light", "light", &["light@1"], name.clone()));
        }
        for (c, _) in toggles(all) {
            if c == 0 && Self::is_light(info) {
                continue;
            }
            let traits: &[&str] = if c == 0 && info.has("Appliance.Control.Electricity") { &["switch.relay@1", "energy.power@1"] } else { &["switch.relay@1"] };
            out.push(device(format!("ch{c}"), "plug", traits, channel_name(c)));
        }
        if info.has("Appliance.RollerShutter.Position") {
            out.push(device("shutter", "shutter", &["cover.position@1"], name.clone()));
        }
        for (c, _) in garage_doors(all) {
            out.push(device(format!("garage{c}"), "garage", &["cover.position@1"], channel_name(c)));
        }
        out
    }
}

fn channel_of(reference: &str, prefix: &str) -> Option<i64> {
    reference.strip_prefix(prefix)?.parse().ok()
}

impl Driver for Meross {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address of the Meross device is required".into()))?;
        let key = secret.as_ref().and_then(|s| s["key"].as_str()).or_else(|| config["key"].as_str()).map(str::trim).filter(|k| !k.is_empty()).map(str::to_string);
        let device_id = config["device_id"].as_str().map(str::trim).filter(|u| !u.is_empty()).map(str::to_string);
        Ok(Meross { host: host.to_string(), key, device_id, info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        let all = self.all()?;
        let devices = self.devices(&info, &all);
        if devices.is_empty() {
            return Err(Error::Unsupported(format!("{}: not handled yet (thermostats and hubs come later)", info.model())));
        }
        Ok(Described { model: info.model(), firmware: info.firmware.clone(), identity: Some(info.uuid.clone()), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let info = self.info()?;
        let all = self.all()?;
        let mut out = vec![];
        let relays = toggles(&all);
        if Self::is_light(&info) {
            let on = relays.iter().find(|(c, _)| *c == 0).map(|(_, on)| *on);
            let mut s = light_state(&all["digest"]["light"], on);
            let capacity = info.abilities["Appliance.Control.Light"]["capacity"].as_i64().unwrap_or(4);
            if capacity & 2 != 0 {
                s.insert("color_temp_min".into(), json!(KELVIN.0));
                s.insert("color_temp_max".into(), json!(KELVIN.1));
            }
            out.push(("light".to_string(), s));
        }
        for (c, on) in relays {
            if c == 0 && Self::is_light(&info) {
                continue;
            }
            let mut s = State::new();
            s.insert("on".into(), json!(on));
            if c == 0 && info.has("Appliance.Control.Electricity") {
                if let Ok(e) = self.call("Appliance.Control.Electricity", "GET", json!({"electricity": {"channel": 0}})) {
                    let e = &e["electricity"];
                    // mW, tenths of a volt, mA.
                    if let Some(p) = e["power"].as_f64() {
                        s.insert("power".into(), json!((p / 100.0).round() / 10.0));
                    }
                    if let Some(v) = e["voltage"].as_f64() {
                        s.insert("voltage".into(), json!((v).round() / 10.0));
                    }
                    if let Some(a) = e["current"].as_f64() {
                        s.insert("current".into(), json!((a / 10.0).round() / 100.0));
                    }
                }
            }
            out.push((format!("ch{c}"), s));
        }
        if info.has("Appliance.RollerShutter.Position") {
            let position = self.call("Appliance.RollerShutter.Position", "GET", json!({"position": []}))?;
            let state = self.call("Appliance.RollerShutter.State", "GET", json!({"state": []})).unwrap_or_default();
            let first = |v: &Value, k: &str| match &v[k] {
                Value::Array(list) => list.first().cloned().unwrap_or_default(),
                other => other.clone(),
            };
            let mut s = State::new();
            if let Some(p) = first(&position, "position")["position"].as_i64().filter(|p| (0..=100).contains(p)) {
                s.insert("position".into(), json!(p));
            }
            let moving = match first(&state, "state")["state"].as_i64() {
                Some(1) => "opening",
                Some(2) => "closing",
                _ => "stopped",
            };
            s.insert("moving".into(), json!(moving));
            s.insert("stoppable".into(), json!(true));
            out.push(("shutter".to_string(), s));
        }
        for (c, open) in garage_doors(&all) {
            let mut s = State::new();
            s.insert("position".into(), json!(if open { 100 } else { 0 }));
            s.insert("moving".into(), json!("stopped"));
            s.insert("stoppable".into(), json!(false));
            out.push((format!("garage{c}"), s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let info = self.info()?;
        let toggle = |channel: i64, on: bool| -> Result<()> {
            if info.has("Appliance.Control.ToggleX") || !info.has("Appliance.Control.Toggle") {
                self.call("Appliance.Control.ToggleX", "SET", json!({"togglex": {"channel": channel, "onoff": i64::from(on)}}))?;
            } else {
                self.call("Appliance.Control.Toggle", "SET", json!({"toggle": {"onoff": i64::from(on)}}))?;
            }
            Ok(())
        };
        match (trait_name, action) {
            ("switch.relay", "set") => {
                let c = channel_of(reference, "ch").ok_or_else(|| Error::Unsupported(reference.to_string()))?;
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()))?;
                toggle(c, on)?;
            }
            ("light", "set") if reference == "light" => {
                let on = params.get("on").and_then(Value::as_bool);
                let mut light = serde_json::Map::new();
                light.insert("channel".into(), json!(0));
                let mut capacity = 0;
                if let Some(b) = params.get("brightness").and_then(Value::as_i64) {
                    light.insert("luminance".into(), json!(b.clamp(1, 100)));
                    capacity |= 4;
                }
                if let Some(c) = params.get("color").and_then(Value::as_str).and_then(rgb) {
                    light.insert("rgb".into(), json!(c));
                    capacity |= 1;
                } else if let Some(k) = params.get("color_temp").and_then(Value::as_i64) {
                    light.insert("temperature".into(), json!(native(k)));
                    capacity |= 2;
                }
                if on == Some(false) {
                    toggle(0, false)?;
                } else {
                    if capacity != 0 {
                        light.insert("capacity".into(), json!(capacity));
                        self.call("Appliance.Control.Light", "SET", json!({"light": light}))?;
                    }
                    // A light payload does not turn every model on: the relay does.
                    if on == Some(true) || capacity != 0 {
                        toggle(0, true)?;
                    }
                }
            }
            ("cover.position", "set") if reference == "shutter" => {
                let p = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("position is required".into()))?;
                self.call("Appliance.RollerShutter.Position", "SET", json!({"position": {"channel": 0, "position": p.clamp(0, 100)}}))?;
            }
            ("cover.position", "stop") if reference == "shutter" => {
                self.call("Appliance.RollerShutter.Position", "SET", json!({"position": {"channel": 0, "position": -1}}))?;
            }
            ("cover.position", "set") => {
                let c = channel_of(reference, "garage").ok_or_else(|| Error::Unsupported(reference.to_string()))?;
                let p = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("position is required".into()))?;
                self.call("Appliance.GarageDoor.State", "SET", json!({"state": {"channel": c, "open": i64::from(p > 0), "uuid": info.uuid}}))?;
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        // Without its key, a Meross device still answers, with a signed error: enough to know it.
        let text = message("Appliance.System.All", "GET", json!({}), "", host::now()).to_string();
        let a = host::request("POST", &format!("http://{host}/config"), &[("Content-Type", "application/json")], Some(text.as_bytes()), PROBE_MS).ok()?;
        let v: Value = serde_json::from_slice(&a.body).ok()?;
        let header = &v["header"];
        if header["namespace"] != "Appliance.System.All" || header["sign"].as_str().is_none() {
            return None;
        }
        let hw = &v["payload"]["all"]["system"]["hardware"];
        let kind = hw["type"].as_str().map(|t| format!("Meross {}", t.to_uppercase()));
        Some(Found {
            model: kind.unwrap_or_else(|| "Meross".into()),
            device_id: hw["uuid"].as_str().map(str::to_string),
            mac: hw["macAddress"].as_str().map(str::to_lowercase),
            note: Some("la clé vient du compte Meross relié dans Réglages › Comptes et services".into()),
            ..Found::default()
        })
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.info()?;
        let mut abilities: Vec<&String> = info.abilities.keys().collect();
        abilities.sort();
        Ok(json!({"type": info.kind, "firmware": info.firmware, "encrypted": info.encrypted(), "abilities": abilities, "digest": self.all()?["digest"]}))
    }
}

module!(Meross);
