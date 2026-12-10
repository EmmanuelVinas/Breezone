//! Gree air conditioners and the brands built on the same Wi-Fi module (Cooper & Hunter, Sinclair,
//! Tosot, Ekokai, some Daitsu, Inventor…), on the local network: JSON over UDP port 7000, its
//! `pack` encrypted, as `greeclimate` (Home Assistant) speaks it.
//!
//! The device gives its own key to whoever binds with the generic one, then answers `status`
//! and `cmd` encrypted with it. The first firmwares use AES in ECB, the newer ones AES-GCM:
//! the binding tries the first, then the second.

pub mod crypto;
#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;

const PORT: u16 = 7000;
const ANSWER_MS: u32 = 1500;
const TRIES: usize = 2;
/// What a unit takes, in °C.
const MIN_C: i64 = 16;
const MAX_C: i64 = 30;
const COLUMNS: &[&str] = &["Pow", "Mod", "SetTem", "TemUn", "TemSen", "WdSpd", "Tur", "Quiet"];

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cipher {
    V1,
    V2,
}

/// `pack`, encrypted with `key`: the text in base64, and the tag of GCM.
pub fn seal(cipher: Cipher, key: &[u8], pack: &Value) -> Option<(String, Option<String>)> {
    let plain = pack.to_string();
    match cipher {
        Cipher::V1 => Some((b64().encode(crypto::ecb_encrypt(key, plain.as_bytes())?), None)),
        Cipher::V2 => {
            let (data, tag) = crypto::gcm_encrypt(key, plain.as_bytes())?;
            Some((b64().encode(data), Some(b64().encode(tag))))
        }
    }
}

/// The `pack` of a message, decrypted with `key`.
pub fn open_pack(cipher: Cipher, key: &[u8], message: &Value) -> Option<Value> {
    let data = b64().decode(message["pack"].as_str()?).ok()?;
    let plain = match cipher {
        Cipher::V1 => crypto::ecb_decrypt(key, &data)?,
        Cipher::V2 => crypto::gcm_decrypt(key, &data, &b64().decode(message["tag"].as_str()?).ok()?)?,
    };
    serde_json::from_slice(&plain).ok()
}

fn generic(cipher: Cipher) -> &'static [u8] {
    match cipher {
        Cipher::V1 => crypto::GENERIC_V1,
        Cipher::V2 => crypto::GENERIC_V2,
    }
}

/// The message around a `pack` (`i` = 1 for the binding, encrypted with the generic key).
pub fn envelope(cipher: Cipher, key: &[u8], mac: &str, pack: &Value, binding: bool) -> Option<Value> {
    let (sealed, tag) = seal(cipher, key, pack)?;
    let mut m = json!({"cid": "app", "i": u8::from(binding), "t": "pack", "uid": 0, "tcid": mac, "pack": sealed});
    if let Some(tag) = tag {
        m["tag"] = json!(tag);
    }
    Some(m)
}

#[derive(Clone, Debug)]
struct Session {
    mac: String,
    key: Vec<u8>,
    cipher: Cipher,
}

pub struct Gree {
    host: String,
    mac: Option<String>,
    session: RefCell<Option<Session>>,
}

fn address(host: &str) -> String {
    if host.contains(':') {
        format!("udp://{host}")
    } else {
        format!("udp://{host}:{PORT}")
    }
}

/// Sends `message` and waits for the answer `accept` takes, a few times: UDP may lose either.
fn ask<T>(host: &str, message: &Value, accept: impl Fn(&Value) -> Option<T>) -> Result<Option<T>> {
    let sub = host::udp(&address(host))?;
    let bytes = message.to_string();
    let mut found = None;
    'tries: for _ in 0..TRIES {
        host::send(sub, bytes.as_bytes())?;
        while let Ok(answer) = host::receive(sub, ANSWER_MS) {
            let Ok(v) = serde_json::from_slice::<Value>(&answer) else { continue };
            if let Some(t) = accept(&v) {
                found = Some(t);
                break 'tries;
            }
        }
    }
    host::unsubscribe(sub);
    Ok(found)
}

/// What a device says of itself when asked `scan`: its MAC, name, firmware and cipher.
pub fn scanned(answer: &Value) -> Option<(Value, Cipher)> {
    [Cipher::V1, Cipher::V2].into_iter().find_map(|c| open_pack(c, generic(c), answer).filter(|p| p["t"] == "dev").map(|p| (p, c)))
}

/// The unit's temperature: some report it with 40 added.
pub fn room_temperature(raw: i64) -> Option<i64> {
    match raw {
        0 => None,
        r if r >= 40 => Some(r - 40),
        r => Some(r),
    }
}

pub fn mode_of(code: i64) -> &'static str {
    match code {
        1 => "cooling",
        2 => "dry",
        3 => "fan",
        4 => "heating",
        _ => "auto",
    }
}

fn code_of(mode: &str) -> Option<i64> {
    Some(match mode {
        "auto" => 0,
        "cooling" => 1,
        "dry" => 2,
        "fan" => 3,
        "heating" => 4,
        _ => return None,
    })
}

impl Gree {
    fn scan(&self) -> Result<(Value, Cipher)> {
        ask(&self.host, &json!({"t": "scan"}), scanned)?.ok_or_else(|| Error::Unreachable(format!("no Gree unit answers at {}", self.host)))
    }

    fn bind(&self) -> Result<Session> {
        let mac = match &self.mac {
            Some(m) => m.clone(),
            None => self.scan()?.0["mac"].as_str().map(str::to_lowercase).ok_or_else(|| Error::Unreachable("the Gree unit gave no MAC".into()))?,
        };
        for cipher in [Cipher::V1, Cipher::V2] {
            let message = envelope(cipher, generic(cipher), &mac, &json!({"mac": mac, "t": "bind", "uid": 0}), true).ok_or_else(|| Error::Invalid("cipher".into()))?;
            let key = ask(&self.host, &message, |v| {
                let p = open_pack(cipher, generic(cipher), v)?;
                (p["t"] == "bindok").then(|| p["key"].as_str().map(|k| k.as_bytes().to_vec()))?
            })?;
            if let Some(key) = key.filter(|k| k.len() == 16) {
                let s = Session { mac: mac.clone(), key, cipher };
                *self.session.borrow_mut() = Some(s.clone());
                return Ok(s);
            }
        }
        Err(Error::Unreachable(format!("the Gree unit at {} does not answer its binding (or another device has its address)", self.host)))
    }

    fn session(&self) -> Result<Session> {
        let known = self.session.borrow().clone();
        match known {
            Some(s) => Ok(s),
            None => self.bind(),
        }
    }

    /// A question with the device's key; bound again once if it stopped answering.
    fn call(&self, pack: Value, answer: &str) -> Result<Value> {
        for again in [false, true] {
            let s = if again { self.bind()? } else { self.session()? };
            let mut p = pack.clone();
            p["mac"] = json!(s.mac);
            let message = envelope(s.cipher, &s.key, &s.mac, &p, false).ok_or_else(|| Error::Invalid("cipher".into()))?;
            if let Some(v) = ask(&self.host, &message, |v| open_pack(s.cipher, &s.key, v).filter(|p| p["t"] == answer))? {
                return Ok(v);
            }
            *self.session.borrow_mut() = None;
        }
        Err(Error::Unreachable(format!("the Gree unit at {} does not answer", self.host)))
    }

    fn status(&self) -> Result<serde_json::Map<String, Value>> {
        let v = self.call(json!({"t": "status", "cols": COLUMNS}), "dat")?;
        let cols = v["cols"].as_array().cloned().unwrap_or_default();
        let dat = v["dat"].as_array().cloned().unwrap_or_default();
        Ok(cols.iter().zip(dat).filter_map(|(c, d)| Some((c.as_str()?.to_string(), d))).collect())
    }
}

impl Driver for Gree {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address of the Gree unit is required".into()))?;
        let mac = config["device_id"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()).filter(|m| !m.is_empty());
        Ok(Gree { host: host.to_string(), mac, session: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let s = self.session()?;
        Ok(Described {
            model: "Gree".into(),
            firmware: None,
            identity: Some(format!("gree-{}", s.mac)),
            devices: vec![device("unit", "climate", &["climate.zone@1"], "Climatiseur Gree")],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let p = self.status()?;
        let num = |k: &str| p.get(k).and_then(Value::as_i64);
        let on = num("Pow") == Some(1);
        let mut st = State::new();
        st.insert("on".into(), json!(on));
        st.insert("mode".into(), json!(if on { mode_of(num("Mod").unwrap_or(0)) } else { "stop" }));
        if let Some(t) = num("SetTem").filter(|_| num("TemUn").unwrap_or(0) == 0) {
            st.insert("setpoint".into(), json!(t));
        }
        if let Some(t) = num("TemSen").and_then(room_temperature) {
            st.insert("room_temp".into(), json!(t));
        }
        // 0 is automatic; 1 to 5, slowest to fastest.
        if let Some(sp) = num("WdSpd").filter(|s| (1..=5).contains(s)) {
            st.insert("speed".into(), json!(sp * 20));
        }
        st.insert("demand".into(), json!(on));
        Ok(vec![("unit".into(), st)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name, action) != ("unit", "climate.zone", "set") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let (mut opt, mut p): (Vec<&str>, Vec<Value>) = (vec![], vec![]);
        let mut put = |k: &'static str, v: Value| {
            opt.push(k);
            p.push(v);
        };
        match (params.get("on").and_then(Value::as_bool), params.get("mode").and_then(Value::as_str)) {
            (_, Some("stop")) | (Some(false), _) => put("Pow", json!(0)),
            (on, Some(m)) => {
                put("Mod", json!(code_of(m).ok_or_else(|| Error::Unsupported(format!("Gree: no mode {m}")))?));
                if on != Some(false) {
                    put("Pow", json!(1));
                }
            }
            (Some(true), None) => put("Pow", json!(1)),
            (None, None) => {}
        }
        if let Some(t) = params.get("setpoint").and_then(Value::as_f64) {
            put("TemUn", json!(0));
            put("SetTem", json!((t.round() as i64).clamp(MIN_C, MAX_C)));
            put("TemRec", json!(0));
        }
        if let Some(s) = params.get("speed").and_then(Value::as_f64) {
            put("WdSpd", json!(((s / 20.0).ceil() as i64).clamp(1, 5)));
        }
        if opt.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        self.call(json!({"t": "cmd", "opt": opt, "p": p}), "res")?;
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let answer = match announced.and_then(|a| a.get("udp")?.get("reply")?.as_str()) {
            Some(reply) => {
                let bytes: Vec<u8> = (0..reply.len() / 2).filter_map(|i| u8::from_str_radix(reply.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
                serde_json::from_slice(&bytes).ok()?
            }
            None => ask(host_, &json!({"t": "scan"}), |v| Some(v.clone())).ok()??,
        };
        let (dev, _) = scanned(&answer)?;
        let mac = dev["mac"].as_str().or_else(|| dev["cid"].as_str())?.to_lowercase();
        let brand = dev["brand"].as_str().filter(|b| !b.is_empty() && *b != "gree").map(|b| format!(" ({b})")).unwrap_or_default();
        Some(Found { model: format!("Gree{brand}"), device_id: Some(mac.clone()), mac: Some(mac), firmware: dev["ver"].as_str().map(str::to_string), ..Found::default() })
    }
}

module!(Gree);
