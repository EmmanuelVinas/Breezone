//! Home Connect: the household appliances of Bosch, Siemens, Neff, Gaggenau and Constructa
//! (washing machines, dryers, dishwashers, ovens, hobs, hoods, fridges, coffee machines), through
//! the official API of Home Connect, as the `home_connect` integration of Home Assistant.
//!
//! The account is an app of the user on developer.home-connect.com (free): its client id and
//! secret, and the code of one authorisation in the browser, traded here for a refresh token;
//! Breezone then renews the access itself (`host::access_token`).
//!
//!   GET  /api/homeappliances                         → {data: {homeappliances: [{haId, name, type, brand, connected}]}}
//!   GET  /api/homeappliances/{haId}/status           → {data: {status: [{key, value}]}}
//!   GET  /api/homeappliances/{haId}/settings         → {data: {settings: [{key, value}]}}
//!   GET  /api/homeappliances/{haId}/programs/available → {data: {programs: [{key, name}]}}
//!   PUT  /api/homeappliances/{haId}/programs/active  {data: {key}}: starts a program
//!   DELETE …/programs/active: stops it;  PUT …/settings/{key} {data: {key, value}}
//!   GET  /api/homeappliances/events                  text/event-stream of every appliance
//!
//! Home Connect allows 1000 calls a day per account: the state is followed through the stream of
//! events (read over TLS, `tls://`), and read again in full only when the stream starts again.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Result, Service, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

pub const API: &str = "https://api.home-connect.com";
const HOST: &str = "api.home-connect.com";
pub const TOKEN_URL: &str = "https://api.home-connect.com/security/oauth/token";
const SCOPES: &str = "IdentifyAppliance Monitor Settings Control";
/// Where the authorisation goes back: the page does not need to exist, its address gives the code.
pub const REDIRECT: &str = "https://localhost/breezone";
const ACCEPT: &str = "application/vnd.bsh.sdk.v1+json";
/// The stream says KEEP-ALIVE every 55 s: without anything for this long, it is opened again.
const STREAM_SILENT_S: i64 = 180;
/// Without the stream, the state is read again this often (the calls of a day are counted).
const POLL_S: i64 = 900;

const OPERATION: &str = "BSH.Common.Status.OperationState";
const DOOR: &str = "BSH.Common.Status.DoorState";
const POWER: &str = "BSH.Common.Setting.PowerState";
const REMOTE_START: &str = "BSH.Common.Status.RemoteControlStartAllowed";
const REMAINING: &str = "BSH.Common.Option.RemainingProgramTime";
const PROGRESS: &str = "BSH.Common.Option.ProgramProgress";
const ACTIVE: &str = "BSH.Common.Root.ActiveProgram";
const SELECTED: &str = "BSH.Common.Root.SelectedProgram";
const FINISHED: &str = "BSH.Common.Event.ProgramFinished";
const CAVITY: &str = "Cooking.Oven.Status.CurrentCavityTemperature";

fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The address to open in a browser to authorise the app.
pub fn authorize_url(client_id: &str) -> String {
    format!("{API}/security/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}", url_encode(client_id), url_encode(REDIRECT), url_encode(SCOPES))
}

/// The code of an authorisation: itself, or taken from the address the browser was sent to.
pub fn code_of(text: &str) -> Option<String> {
    let t = text.trim();
    let code = match t.split_once("code=") {
        Some((_, rest)) => rest.split('&').next().unwrap_or_default(),
        None => t,
    };
    (!code.is_empty() && !code.contains(' ')).then(|| code.replace("%3D", "=").replace("%2F", "/").replace("%2B", "+"))
}

/// The last word of a value of Home Connect: "BSH.Common.EnumType.DoorState.Open" → "Open".
fn last(v: &Value) -> &str {
    v.as_str().and_then(|s| s.rsplit('.').next()).unwrap_or_default()
}

pub fn operation_text(state: &str) -> &'static str {
    match state {
        "Inactive" => "Inactif",
        "Ready" => "Prêt",
        "DelayedStart" => "Départ différé",
        "Run" => "En cours",
        "Pause" => "En pause",
        "ActionRequired" => "Action demandée",
        "Finished" => "Terminé",
        "Error" => "En erreur",
        "Aborting" => "Annulation",
        _ => "Inconnu",
    }
}

fn unreachable(e: impl std::fmt::Display) -> Error {
    Error::Unreachable(format!("Home Connect : {e}"))
}

/// A call of the API with the account's access: its `data`, `Null` for an answer without body.
pub fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let token = host::access_token()?;
    let auth = format!("Bearer {token}");
    let text = body.map(Value::to_string);
    let headers = [("Authorization", auth.as_str()), ("Accept", ACCEPT), ("Accept-Language", "fr-FR"), ("Content-Type", ACCEPT)];
    let a = host::request(method, &format!("{API}{path}"), &headers, text.as_deref().map(str::as_bytes), 20_000)?;
    let v: Value = a.json().unwrap_or(Value::Null);
    match a.status {
        200..=299 => Ok(v["data"].clone()),
        401 => Err(Error::Invalid("Home Connect refuse l'accès : connectez à nouveau le compte".into())),
        429 => Err(unreachable("trop d'appels aujourd'hui (1000 par jour), réessayez plus tard")),
        s => {
            let e = &v["error"];
            let key = e["key"].as_str().unwrap_or_default();
            let said = e["description"].as_str().map(str::to_string).unwrap_or_else(|| format!("HTTP {s}"));
            if key.contains("RemoteControlStartNotAllowed") || key.contains("RemoteStart") {
                return Err(Error::Invalid("activez le démarrage à distance sur l'appareil, puis réessayez".into()));
            }
            Err(if s == 409 || s == 403 { Error::Unsupported(format!("Home Connect : {said}")) } else { unreachable(said) })
        }
    }
}

/// An appliance and what is known of it, kept from the events.
#[derive(Clone, Debug, Default)]
pub struct Appliance {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub brand: String,
    pub connected: bool,
    /// The last value of each key heard (status, setting, option, root).
    pub values: BTreeMap<String, Value>,
    /// The programs it starts from Breezone: (key, name).
    pub programs: Vec<(String, String)>,
    /// When it was read in full.
    pub synced: Option<i64>,
}

impl Appliance {
    fn has(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    fn label(&self, suffix: &str) -> String {
        format!("{} – {suffix}", self.name)
    }

    /// The devices it makes in Breezone.
    pub fn devices(&self) -> Vec<DeviceInfo> {
        let id = &self.id;
        let mut out = vec![device(id.clone(), "appliance", &["generic.sensor@1"], self.name.clone())];
        if self.has(POWER) {
            out.push(device(format!("{id}/power"), "switch", &["generic.switch@1"], self.label("marche")));
        }
        if self.has(DOOR) {
            out.push(device(format!("{id}/door"), "sensor", &["sensor.contact@1"], self.label("porte")));
        }
        if self.has(CAVITY) {
            out.push(device(format!("{id}/temperature"), "sensor", &["generic.sensor@1"], self.label("température")));
        }
        if !self.programs.is_empty() {
            out.push(device(format!("{id}/program"), "other", &["generic.select@1"], self.label("programme")));
            out.push(device(format!("{id}/stop"), "other", &["generic.button@1"], self.label("arrêter le programme")));
        }
        out.push(device(format!("{id}/finished"), "other", &["button@1"], self.label("programme terminé")));
        out
    }

    fn program_name(&self, key: &str) -> String {
        self.programs.iter().find(|(k, _)| k == key).map(|(_, n)| n.clone()).unwrap_or_else(|| key.rsplit('.').next().unwrap_or(key).to_string())
    }

    pub fn states(&self) -> Vec<(String, State)> {
        let id = &self.id;
        let v = |k: &str| self.values.get(k);
        let mut out = vec![];
        let operation = v(OPERATION).map(last).unwrap_or_default();
        let mut main = State::new();
        let text = if !self.connected { "Déconnecté" } else { operation_text(operation) };
        main.insert("text".into(), json!(text));
        let running = matches!(operation, "Run" | "Pause" | "DelayedStart");
        if let Some(s) = v(REMAINING).and_then(Value::as_f64).filter(|_| running) {
            main.insert("value".into(), json!((s / 60.0).round()));
            main.insert("unit".into(), json!("min"));
        }
        out.push((id.clone(), main));
        if let Some(p) = v(POWER) {
            out.push((format!("{id}/power"), State::from_iter([("on".to_string(), json!(last(p) == "On"))])));
        }
        if let Some(d) = v(DOOR) {
            out.push((format!("{id}/door"), State::from_iter([("open".to_string(), json!(last(d) == "Open"))])));
        }
        if let Some(t) = v(CAVITY).and_then(Value::as_f64) {
            out.push((format!("{id}/temperature"), State::from_iter([("value".to_string(), json!(t)), ("unit".to_string(), json!("°C"))])));
        }
        if !self.programs.is_empty() {
            let mut s = State::new();
            s.insert("options".into(), json!(self.programs.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>()));
            let current = v(ACTIVE).or_else(|| v(SELECTED)).and_then(Value::as_str).filter(|k| !k.is_empty());
            s.insert("value".into(), json!(current.map(|k| self.program_name(k)).unwrap_or_default()));
            out.push((format!("{id}/program"), s));
        }
        out
    }

    /// What an item of an event changes; true when a program has just finished.
    pub fn heard(&mut self, item: &Value) -> bool {
        let Some(key) = item["key"].as_str() else { return false };
        if key == FINISHED {
            return last(&item["value"]) == "Present";
        }
        self.values.insert(key.to_string(), item["value"].clone());
        if key == OPERATION && last(&item["value"]) != "Run" {
            self.values.remove(PROGRESS);
        }
        false
    }
}

/// The stream of events, read from TLS: the HTTP answer, its chunks, then its events.
#[derive(Default)]
pub struct Stream {
    buf: Vec<u8>,
    headers_done: bool,
    chunked: bool,
    /// The text of the events, out of its chunks.
    text: String,
}

/// An event of the stream: its type, the appliance and its data.
#[derive(Debug, PartialEq)]
pub struct Event {
    pub kind: String,
    pub appliance: String,
    pub data: Value,
}

impl Stream {
    pub fn request(token: &str) -> Vec<u8> {
        format!("GET /api/homeappliances/events HTTP/1.1\r\nHost: {HOST}\r\nAuthorization: Bearer {token}\r\nAccept: text/event-stream\r\nAccept-Language: fr-FR\r\nCache-Control: no-cache\r\n\r\n").into_bytes()
    }

    /// The bytes read: the events they end, or the HTTP status that refused the stream.
    pub fn feed(&mut self, data: &[u8]) -> std::result::Result<Vec<Event>, u16> {
        self.buf.extend_from_slice(data);
        if !self.headers_done {
            let Some(end) = self.buf.windows(4).position(|w| w == b"\r\n\r\n") else { return Ok(vec![]) };
            let head = String::from_utf8_lossy(&self.buf[..end]).to_lowercase();
            let status: u16 = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            if status != 200 {
                return Err(status);
            }
            self.chunked = head.contains("transfer-encoding: chunked");
            self.headers_done = true;
            self.buf.drain(..end + 4);
        }
        if self.chunked {
            while let Some(line_end) = self.buf.windows(2).position(|w| w == b"\r\n") {
                let size_text = String::from_utf8_lossy(&self.buf[..line_end]).to_string();
                let Ok(size) = usize::from_str_radix(size_text.split(';').next().unwrap_or_default().trim(), 16) else {
                    self.buf.clear();
                    break;
                };
                if self.buf.len() < line_end + 2 + size + 2 {
                    break;
                }
                let chunk = self.buf[line_end + 2..line_end + 2 + size].to_vec();
                self.text.push_str(&String::from_utf8_lossy(&chunk));
                self.buf.drain(..line_end + 2 + size + 2);
            }
        } else {
            // Without chunks, the bytes cut inside a character wait for the next ones.
            let upto = match std::str::from_utf8(&self.buf) {
                Ok(_) => self.buf.len(),
                Err(e) => e.valid_up_to(),
            };
            self.text.push_str(&String::from_utf8_lossy(&self.buf[..upto]));
            self.buf.drain(..upto);
        }
        let text = self.text.replace("\r\n", "\n");
        let mut events = vec![];
        let mut rest = text.as_str();
        while let Some(end) = rest.find("\n\n") {
            let block = &rest[..end];
            rest = &rest[end + 2..];
            let mut e = Event { kind: String::new(), appliance: String::new(), data: Value::Null };
            let mut data = String::new();
            for line in block.lines() {
                if let Some(v) = line.strip_prefix("event:") {
                    e.kind = v.trim().to_string();
                } else if let Some(v) = line.strip_prefix("id:") {
                    e.appliance = v.trim().to_string();
                } else if let Some(v) = line.strip_prefix("data:") {
                    data.push_str(v.trim());
                }
            }
            e.data = breezone_module_sdk::serde_json::from_str(&data).unwrap_or(Value::Null);
            if !e.kind.is_empty() {
                events.push(e);
            }
        }
        self.text = rest.to_string();
        Ok(events)
    }
}

pub struct HomeConnect {
    appliances: RefCell<Vec<Appliance>>,
    stream: RefCell<Option<(u32, Stream)>>,
    /// When the stream last said something.
    heard_at: Cell<i64>,
}

impl HomeConnect {
    fn list() -> Result<Vec<Appliance>> {
        let data = call("GET", "/api/homeappliances", None)?;
        Ok(data["homeappliances"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| {
                Some(Appliance {
                    id: a["haId"].as_str()?.to_string(),
                    name: a["name"].as_str().filter(|n| !n.is_empty()).or(a["type"].as_str()).unwrap_or("Appareil").to_string(),
                    kind: a["type"].as_str().unwrap_or_default().to_string(),
                    brand: a["brand"].as_str().unwrap_or_default().to_string(),
                    connected: a["connected"].as_bool().unwrap_or(false),
                    ..Appliance::default()
                })
            })
            .collect())
    }

    /// Reads an appliance in full (2 or 3 calls): its status, its settings, its program.
    fn sync(a: &mut Appliance) {
        if !a.connected {
            return;
        }
        for (path, list) in [("status", "status"), ("settings", "settings")] {
            match call("GET", &format!("/api/homeappliances/{}/{path}", a.id), None) {
                Ok(d) => {
                    for item in d[list].as_array().into_iter().flatten() {
                        a.heard(item);
                    }
                }
                Err(e) => host::log("info", &format!("{} {path}: {e:?}", a.id)),
            }
        }
        if matches!(a.values.get(OPERATION).map(last), Some("Run" | "Pause" | "DelayedStart")) {
            if let Ok(p) = call("GET", &format!("/api/homeappliances/{}/programs/active", a.id), None) {
                if let Some(k) = p["key"].as_str() {
                    a.values.insert(ACTIVE.into(), json!(k));
                }
                for o in p["options"].as_array().into_iter().flatten() {
                    a.heard(o);
                }
            }
        } else {
            a.values.remove(ACTIVE);
        }
        a.synced = Some(host::now());
    }

    fn programs(a: &mut Appliance) {
        if !a.connected {
            return;
        }
        if let Ok(d) = call("GET", &format!("/api/homeappliances/{}/programs/available", a.id), None) {
            a.programs = d["programs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| {
                    let key = p["key"].as_str()?.to_string();
                    let name = p["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| key.rsplit('.').next().unwrap_or(&key).to_string());
                    Some((key, name))
                })
                .collect();
        }
    }

    /// The stream of events, opened again when it went silent.
    fn ensure_stream(&self) {
        let now = host::now();
        let open = self.stream.borrow().is_some();
        if open && now - self.heard_at.get() < STREAM_SILENT_S {
            return;
        }
        if let Some((sub, _)) = self.stream.borrow_mut().take() {
            host::unsubscribe(sub);
        }
        let Ok(token) = host::access_token() else { return };
        match host::subscribe(&format!("tls://{HOST}:443")) {
            Ok(sub) => {
                if host::send(sub, &Stream::request(&token)).is_ok() {
                    *self.stream.borrow_mut() = Some((sub, Stream::default()));
                    self.heard_at.set(now);
                    // What happened while it was closed: read again once it is open.
                    for a in self.appliances.borrow_mut().iter_mut() {
                        a.synced = None;
                    }
                } else {
                    host::unsubscribe(sub);
                }
            }
            Err(e) => host::log("info", &format!("Home Connect events not heard ({e:?}): read every {POLL_S} s")),
        }
    }

    fn streaming(&self) -> bool {
        self.stream.borrow().is_some() && host::now() - self.heard_at.get() < STREAM_SILENT_S
    }

    fn appliance<T>(&self, reference: &str, f: impl FnOnce(&Appliance) -> Result<T>) -> Result<T> {
        let id = reference.split('/').next().unwrap_or_default();
        let list = self.appliances.borrow();
        let a = list.iter().find(|a| a.id == id).ok_or_else(|| Error::Unsupported(reference.to_string()))?;
        f(a)
    }
}

impl Driver for HomeConnect {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(HomeConnect { appliances: RefCell::default(), stream: RefCell::default(), heard_at: Cell::new(0) })
    }

    fn describe(&self) -> Result<Described> {
        let mut list = Self::list()?;
        let known = self.appliances.borrow().clone();
        for a in list.iter_mut() {
            match known.iter().find(|k| k.id == a.id) {
                Some(k) => {
                    a.values = k.values.clone();
                    a.programs = k.programs.clone();
                    a.synced = k.synced;
                }
                None => {
                    Self::sync(a);
                    Self::programs(a);
                }
            }
        }
        let devices = list.iter().flat_map(Appliance::devices).collect();
        *self.appliances.borrow_mut() = list;
        Ok(Described { model: "Home Connect".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        if self.appliances.borrow().is_empty() {
            self.describe()?;
        }
        self.ensure_stream();
        let now = host::now();
        let every = if self.streaming() { i64::MAX } else { POLL_S };
        for a in self.appliances.borrow_mut().iter_mut() {
            if a.synced.is_none_or(|t| now - t >= every) {
                Self::sync(a);
            }
        }
        Ok(self.appliances.borrow().iter().flat_map(Appliance::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        // Only an appliance of this account.
        self.appliance(reference, |_| Ok(()))?;
        match (part, trait_name, action) {
            ("power", "generic.switch", "set") => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()))?;
                // Off where the appliance knows it, else standby.
                let off = self.appliance(reference, |a| Ok(if a.kind == "Oven" || a.kind == "CoffeeMaker" || a.kind == "Hood" { "Standby" } else { "Off" }))?;
                let value = format!("BSH.Common.EnumType.PowerState.{}", if on { "On" } else { off });
                call("PUT", &format!("/api/homeappliances/{id}/settings/{POWER}"), Some(&json!({"data": {"key": POWER, "value": value}})))?;
                if let Some(a) = self.appliances.borrow_mut().iter_mut().find(|a| a.id == id) {
                    a.values.insert(POWER.into(), json!(value));
                }
            }
            ("program", "generic.select", "set") => {
                let name = params.get("value").and_then(Value::as_str).ok_or_else(|| Error::Invalid("value is required".into()))?;
                let key = self.appliance(reference, |a| {
                    if a.values.get(REMOTE_START).and_then(Value::as_bool) == Some(false) {
                        return Err(Error::Invalid("activez le démarrage à distance sur l'appareil, puis réessayez".into()));
                    }
                    a.programs.iter().find(|(_, n)| n == name).map(|(k, _)| k.clone()).ok_or_else(|| Error::Invalid(format!("programme inconnu « {name} »")))
                })?;
                call("PUT", &format!("/api/homeappliances/{id}/programs/active"), Some(&json!({"data": {"key": key}})))?;
                if let Some(a) = self.appliances.borrow_mut().iter_mut().find(|a| a.id == id) {
                    a.values.insert(ACTIVE.into(), json!(key));
                }
            }
            ("stop", "generic.button", "press") => {
                call("DELETE", &format!("/api/homeappliances/{id}/programs/active"), None)?;
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let events = {
            let mut s = self.stream.borrow_mut();
            let Some((sub, stream)) = s.as_mut().filter(|(sub, _)| *sub == subscription) else { return Ok(()) };
            match stream.feed(data) {
                Ok(e) => e,
                Err(status) => {
                    host::log("info", &format!("Home Connect events refused: HTTP {status}"));
                    host::unsubscribe(*sub);
                    *s = None;
                    return Ok(());
                }
            }
        };
        self.heard_at.set(host::now());
        let mut changed = false;
        for e in events {
            let mut list = self.appliances.borrow_mut();
            let Some(a) = list.iter_mut().find(|a| a.id == e.appliance) else { continue };
            match e.kind.as_str() {
                "STATUS" | "NOTIFY" | "EVENT" => {
                    for item in e.data["items"].as_array().into_iter().flatten() {
                        if a.heard(item) {
                            host::pressed(&format!("{}/finished", a.id), 1, "single");
                        }
                        changed = true;
                    }
                }
                "CONNECTED" | "PAIRED" => {
                    a.connected = true;
                    a.synced = None;
                    changed = true;
                }
                "DISCONNECTED" | "DEPAIRED" => {
                    a.connected = false;
                    changed = true;
                }
                _ => {}
            }
        }
        if changed {
            host::changed();
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let list: Vec<Value> = self
            .appliances
            .borrow()
            .iter()
            .map(|a| json!({"type": a.kind, "brand": a.brand, "connected": a.connected, "values": a.values, "programs": a.programs.iter().map(|(k, _)| k).collect::<Vec<_>>()}))
            .collect();
        Ok(json!({"appliances": list, "streaming": self.streaming()}))
    }
}

pub struct Account;

impl Service for Account {
    /// The code of the authorisation is traded once for the refresh token; then the appliances
    /// must answer, and their names are shown with the account.
    fn check() -> Result<()> {
        let a = host::account("homeconnect")?;
        let client_id =
            a["client_id"].as_str().map(str::trim).filter(|c| !c.is_empty()).ok_or_else(|| Error::Invalid("l'ID client de l'application Home Connect est requis".into()))?;
        let secret = a["client_secret"].as_str().map(str::trim).filter(|c| !c.is_empty()).ok_or_else(|| Error::Invalid("le secret client est requis".into()))?;
        let code = a["code"].as_str().and_then(code_of);
        if a["refresh_token"].as_str().is_none_or(str::is_empty) || code.is_some() {
            let Some(code) = code else {
                return Err(Error::Invalid(format!(
                    "autorisez Breezone : ouvrez {}, connectez-vous avec le compte Home Connect, puis copiez l'adresse obtenue (même si la page ne s'affiche pas) dans « Code »",
                    authorize_url(client_id)
                )));
            };
            let form = format!(
                "grant_type=authorization_code&client_id={}&client_secret={}&code={}&redirect_uri={}",
                url_encode(client_id),
                url_encode(secret),
                url_encode(&code),
                url_encode(REDIRECT)
            );
            let r = host::request("POST", TOKEN_URL, &[("Content-Type", "application/x-www-form-urlencoded")], Some(form.as_bytes()), 20_000)?;
            let v: Value = r.json().unwrap_or(Value::Null);
            if r.status != 200 || v["refresh_token"].as_str().is_none() {
                let said = v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("refusé").to_string();
                return Err(Error::Invalid(format!(
                    "Home Connect refuse le code ({said}) : ouvrez à nouveau l'adresse d'autorisation, le code ne sert qu'une fois et quelques minutes"
                )));
            }
            host::account_update(&json!({
                "code": null,
                "refresh_token": v["refresh_token"],
                "access_token": v["access_token"],
                "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(86_400),
            }))?;
        }
        let names: Vec<Value> = HomeConnect::list()?.iter().map(|a| json!(a.name)).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: HomeConnect, service: Account);
