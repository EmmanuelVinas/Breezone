//! Heatzy pilot-wire boxes (Pilote, Pilote Pro) and heaters (Glow, Onyx, Shine, Bloom), through
//! the account of the Heatzy app: Heatzy has no local interface, its boxes speak to the Gizwits
//! cloud (`euapi.gizwits.com`), as Home Assistant and Gladys reach them.
//!
//! The account signs in (`POST /app/login`), lists its boxes (`GET /app/bindings`), reads the last
//! state of each (`GET /app/devdata/{did}/latest`) and gives orders (`POST /app/control/{did}`).
//! The first Pilote speaks Chinese words in its state and takes a raw frame; the others take the
//! mode by its name. `timer_switch` is the box's own schedule (« Planning »).

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Map, Result, Service, State, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

const API: &str = "https://euapi.gizwits.com/app";
/// The application id of the Heatzy app at Gizwits.
const APP_ID: &str = "c70a66ff039d41b4a220e198b0fcc8b3";
/// The first Pilote: Chinese words, raw frames.
const PILOTE_V1: &str = "9420ae048da545c88fc6274d204dd25f";
const TRAIT: &str = "climate.heater";
/// Gizwits: the token is no longer valid.
const TOKEN_INVALID: i64 = 9004;

/// Breezone's mode, the box's name for it, the first Pilote's word and frame.
const MODES: &[(&str, &str, &str, Option<u8>)] = &[
    ("comfort", "cft", "舒适", Some(0)),
    ("eco", "eco", "经济", Some(1)),
    ("frost", "fro", "解冻", Some(2)),
    ("off", "stop", "停止", Some(3)),
    ("comfort_1", "cft1", "", None),
    ("comfort_2", "cft2", "", None),
];

fn headers(token: Option<&str>) -> Vec<(&str, &str)> {
    let mut h = vec![("X-Gizwits-Application-Id", APP_ID), ("Content-Type", "application/json"), ("Accept", "application/json")];
    if let Some(t) = token {
        h.push(("X-Gizwits-User-token", t));
    }
    h
}

/// A call to Gizwits: its answer, or its `error_code` as an error.
fn call(method: &str, path: &str, token: Option<&str>, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    let answer = host::request(method, &format!("{API}{path}"), &headers(token), body.as_deref().map(str::as_bytes), 10_000)?;
    let v: Value = breezone_module_sdk::serde_json::from_slice(&answer.body).unwrap_or(Value::Null);
    if let Some(code) = v["error_code"].as_i64() {
        let message = v["error_message"].as_str().unwrap_or_default();
        return Err(match code {
            TOKEN_INVALID => Error::Unreachable(format!("Heatzy : session expirée ({message})")),
            9020 | 9005 => Error::Invalid("Heatzy refuse l'e-mail ou le mot de passe".into()),
            _ => Error::Unreachable(format!("Heatzy : {code} {message}")),
        });
    }
    if !(200..300).contains(&answer.status) {
        return Err(Error::Unreachable(format!("Heatzy : HTTP {}", answer.status)));
    }
    Ok(v)
}

/// Signs in: the token and when it expires.
fn sign_in(a: &Value) -> Result<(String, i64)> {
    let email = a["email"].as_str().map(str::trim).filter(|e| !e.is_empty()).ok_or_else(|| Error::Invalid("l'e-mail du compte Heatzy est requis".into()))?;
    let password = a["password"].as_str().filter(|p| !p.is_empty()).ok_or_else(|| Error::Invalid("le mot de passe du compte Heatzy est requis".into()))?;
    let v = call("POST", "/login", None, Some(&json!({"username": email, "password": password, "lang": "en"})))?;
    let token = v["token"].as_str().ok_or_else(|| Error::Unreachable("Heatzy ne donne pas de session".into()))?;
    Ok((token.to_string(), v["expire_at"].as_i64().unwrap_or(0)))
}

/// The boxes of the account, by did: name and product.
fn boxes(token: &str) -> Result<Map<String, Value>> {
    let v = call("GET", "/bindings?limit=100&skip=0", Some(token), None)?;
    let mut out = Map::new();
    for d in v["devices"].as_array().into_iter().flatten() {
        let Some(did) = d["did"].as_str() else { continue };
        let name = d["dev_alias"].as_str().filter(|n| !n.trim().is_empty()).or(d["product_name"].as_str()).unwrap_or("Heatzy");
        out.insert(did.into(), json!({"name": name, "product_key": d["product_key"], "product": d["product_name"]}));
    }
    Ok(out)
}

/// The state of a box from its last `attr`.
fn state_of(attr: &Value, first: bool) -> Option<State> {
    let word = attr["mode"].as_str()?;
    let mode = MODES.iter().find(|(_, name, v1, _)| if first { *v1 == word } else { *name == word }).map(|(m, ..)| *m)?;
    let scheduled = attr["timer_switch"].as_i64() == Some(1);
    let measures = attr.get("cur_temp").is_some_and(Value::is_number);
    let mut modes: Vec<&str> = vec![];
    if attr.get("timer_switch").is_some() {
        modes.push("schedule");
    }
    // The boxes that measure the room also know Confort -1 °C and -2 °C.
    modes.extend(MODES.iter().filter(|(m, _, _, frame)| frame.is_some() || (!first && (measures || *m == mode))).map(|(m, ..)| *m));
    let mut s = State::new();
    s.insert("mode".into(), json!(if scheduled { "schedule" } else { mode }));
    s.insert("modes".into(), json!(modes));
    if let Some(t) = attr["cur_temp"].as_f64() {
        s.insert("room_temp".into(), json!(t / 10.0));
    }
    Some(s)
}

/// What to send for a mode.
fn order_of(mode: &str, first: bool, has_schedule: bool) -> Result<Value> {
    if mode == "schedule" {
        return if has_schedule { Ok(json!({"attrs": {"timer_switch": 1}})) } else { Err(Error::Invalid("ce boîtier n'a pas de planning".into())) };
    }
    let (_, name, _, frame) = MODES.iter().find(|(m, ..)| *m == mode).ok_or_else(|| Error::Invalid(format!("{mode} : pas un mode de radiateur")))?;
    if first {
        let frame = frame.ok_or_else(|| Error::Invalid(format!("{mode} : pas un mode du premier Pilote")))?;
        return Ok(json!({"raw": [1, 1, frame]}));
    }
    let mut attrs = json!({"mode": name});
    if has_schedule {
        attrs["timer_switch"] = json!(0);
    }
    Ok(json!({"attrs": attrs}))
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("heatzy")?;
        let (token, expire_at) = sign_in(&a)?;
        let devices = boxes(&token)?;
        let names: Vec<Value> = devices.values().map(|d| d["name"].clone()).collect();
        host::account_update(&json!({"token": token, "expire_at": expire_at, "devices": devices, "shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

pub struct Heatzy {
    /// A session made by the driver once the account's one expired.
    token: RefCell<Option<String>>,
    /// The boxes that have a schedule of their own, at the last reading.
    schedules: RefCell<BTreeSet<String>>,
}

impl Heatzy {
    fn account() -> Result<Value> {
        host::account("heatzy").map_err(|_| Error::Invalid("connectez le compte Heatzy dans Réglages › Comptes et services".into()))
    }

    fn devices(a: &Value) -> BTreeMap<String, (String, bool)> {
        a["devices"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(did, d)| (did.clone(), (d["name"].as_str().unwrap_or("Heatzy").to_string(), d["product_key"].as_str() == Some(PILOTE_V1))))
            .collect()
    }

    fn token(&self, a: &Value) -> Result<String> {
        if let Some(t) = self.token.borrow().clone() {
            return Ok(t);
        }
        match a["token"].as_str() {
            Some(t) if a["expire_at"].as_i64().unwrap_or(0) > host::now() + 60 => Ok(t.to_string()),
            _ => self.renew(a),
        }
    }

    fn renew(&self, a: &Value) -> Result<String> {
        let (token, _) = sign_in(a)?;
        *self.token.borrow_mut() = Some(token.clone());
        Ok(token)
    }

    /// A call with the session, signed in again once if it expired.
    fn with_session(&self, a: &Value, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        match call(method, path, Some(&self.token(a)?), body) {
            Err(Error::Unreachable(m)) if m.contains("session expirée") => call(method, path, Some(&self.renew(a)?), body),
            other => other,
        }
    }
}

impl Driver for Heatzy {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Heatzy { token: RefCell::new(None), schedules: RefCell::new(BTreeSet::new()) })
    }

    fn describe(&self) -> Result<Described> {
        let devices = Self::devices(&Self::account()?).into_iter().map(|(did, (name, _))| device(did, TRAIT, &["climate.heater@1"], name)).collect();
        Ok(Described { model: "Heatzy".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let a = Self::account()?;
        let mut out = vec![];
        for (did, (_, first)) in Self::devices(&a) {
            match self.with_session(&a, "GET", &format!("/devdata/{did}/latest"), None) {
                Ok(v) => {
                    let attr = &v["attr"];
                    if attr.get("timer_switch").is_some() {
                        self.schedules.borrow_mut().insert(did.clone());
                    }
                    if let Some(s) = state_of(attr, first) {
                        out.push((did, s));
                    }
                }
                Err(e @ Error::Invalid(_)) => return Err(e),
                Err(e) => host::log("info", &format!("{did}: {e:?}")),
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (trait_name, action) != (TRAIT, "set") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let a = Self::account()?;
        // Only a box of this account.
        let (_, first) = Self::devices(&a).remove(reference).ok_or_else(|| Error::Invalid(format!("{reference} : inconnu de ce compte")))?;
        let mode = params.get("mode").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`mode` est requis".into()))?;
        let order = order_of(mode, first, self.schedules.borrow().contains(reference))?;
        self.with_session(&a, "POST", &format!("/control/{reference}"), Some(&order)).map(|_| ())
    }

    fn diagnostic(&self) -> Result<Value> {
        let a = Self::account().unwrap_or(Value::Null);
        Ok(json!({"boxes": Self::devices(&a).len(), "with_schedule": self.schedules.borrow().len(), "session_renewed": self.token.borrow().is_some()}))
    }
}

module!(driver: Heatzy, service: Account);

#[cfg(test)]
mod tests;
