//! UniFi Protect, through the console (Cloud Key, UDM, UNVR…) on the local network: its official
//! « Integration » API, with an API key made in UniFi OS (Settings › Control Plane ›
//! Integrations), as `unifiprotect` (Home Assistant, uiprotect) speaks it without a login.
//!
//!   GET https://<console>/proxy/protect/integration/v1/meta/info   → {"applicationVersion"}
//!   GET …/v1/cameras  → [{id, name, mac, state: CONNECTED, type?, featureFlags}]
//!   GET …/v1/lights   → [{id, name, isPirMotionDetected, isLightOn, lastMotion}]
//!   GET …/v1/sensors  → [{id, name, mountType, isOpened, isMotionDetected, stats: {temperature: {value}…},
//!                         batteryStatus: {percentage}, leakDetectedAt}]
//!   GET …/v1/cameras/{id}/snapshot → JPEG
//!   GET | POST {"qualities": ["high"]} …/v1/cameras/{id}/rtsps-stream → {"high": "rtsps://<console>:7441/<alias>?enableSrtp"}:
//!       the live video, read in plain RTSP at rtsp://<console>:7447/<alias> (the same alias)
//!   WSS …/v1/subscribe/events → {"type": "add"|"update", "item": {id, type: motion|ring|smartDetectZone…,
//!                                 start, end, device, smartDetectTypes}}
//!
//! The console has its own certificate: accepted on the local network only. Motion on a camera
//! lasts while its event is open; a ring is a press of the doorbell.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, DeviceInfo, Driver, Error, Found, Picture, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;

const TIMEOUT_MS: u32 = 8000;
/// An event left open longer than this is taken as over (its end was missed).
const EVENT_AT_MOST_S: i64 = 120;

pub struct Protect {
    host: String,
    key: String,
    device_id: Option<String>,
    events: RefCell<Option<u32>>,
    /// Open events: id → (camera, kind, start in s).
    open: RefCell<BTreeMap<String, (String, String, i64)>>,
    /// The last event of each camera: (kind, time in s).
    last: RefCell<BTreeMap<String, (String, i64)>>,
}

/// The key told by `last_event` ("motion", "person", "vehicle", "animal", "package", "ring").
pub fn event_kind(item: &Value) -> Option<String> {
    match item["type"].as_str()? {
        "ring" => Some("ring".into()),
        "motion" => Some("motion".into()),
        "smartDetectZone" | "smartDetectLine" => {
            let types = item["smartDetectTypes"].as_array();
            let first = types.and_then(|t| t.first()).and_then(Value::as_str).unwrap_or("motion");
            Some(if first == "licensePlate" { "vehicle".into() } else { first.to_string() })
        }
        _ => None,
    }
}

fn doorbell(camera: &Value) -> bool {
    let words = format!("{} {}", camera["type"].as_str().unwrap_or(""), camera["modelKey"].as_str().unwrap_or("")).to_lowercase();
    words.contains("doorbell")
}

fn refused() -> Error {
    Error::Invalid("la console UniFi refuse la clé d'API : créez-en une dans UniFi OS › Paramètres › Control Plane › Intégrations".into())
}

impl Protect {
    fn base(&self) -> String {
        format!("https://{}/proxy/protect/integration/v1", self.host)
    }

    fn get(&self, path: &str) -> Result<Value> {
        let a = host::request_insecure("GET", &format!("{}{path}", self.base()), &[("X-API-KEY", &self.key), ("Accept", "application/json")], None, TIMEOUT_MS)?;
        match a.status {
            200 => a.json(),
            401 | 403 => Err(refused()),
            404 => Err(Error::Unsupported("cette console n'a pas l'API d'intégration de Protect : mettez Protect à jour (5.3 ou plus)".into())),
            s => Err(Error::Unreachable(format!("UniFi Protect: HTTP {s}"))),
        }
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value> {
        let body = body.to_string();
        let a = host::request_insecure(
            "POST",
            &format!("{}{path}", self.base()),
            &[("X-API-KEY", &self.key), ("Accept", "application/json"), ("Content-Type", "application/json")],
            Some(body.as_bytes()),
            TIMEOUT_MS,
        )?;
        match a.status {
            200 | 201 => a.json(),
            401 | 403 => Err(refused()),
            s => Err(Error::Unreachable(format!("UniFi Protect: HTTP {s}"))),
        }
    }

    /// The RTSP address of a camera's live video: the alias of its high quality stream, made if
    /// it has none yet.
    fn rtsp(&self, id: &str) -> Result<String> {
        let path = format!("/cameras/{id}/rtsps-stream");
        let mut streams = self.get(&path).unwrap_or(Value::Null);
        if streams["high"].as_str().is_none() {
            streams = self.post(&path, &json!({"qualities": ["high"]}))?;
        }
        let given = streams["high"].as_str().ok_or_else(|| Error::Unreachable("UniFi Protect gives no stream for this camera".into()))?;
        let alias =
            given.split('?').next().and_then(|u| u.rsplit('/').next()).filter(|a| !a.is_empty()).ok_or_else(|| Error::Invalid(format!("UniFi Protect: {given} has no alias")))?;
        let console = self.host.split(':').next().unwrap_or(&self.host);
        Ok(format!("rtsp://{console}:7447/{alias}"))
    }

    fn list(&self, what: &str) -> Vec<Value> {
        self.get(&format!("/{what}")).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
    }

    fn cameras(&self) -> Result<Vec<Value>> {
        let v = self.get("/cameras")?;
        Ok(v.as_array().cloned().unwrap_or_default())
    }

    /// Listens to the events of the console, once.
    fn listen(&self) {
        if self.events.borrow().is_some() {
            return;
        }
        let url = format!("wss://{}/proxy/protect/integration/v1/subscribe/events", self.host);
        match host::subscribe_with(&url, &[("X-API-KEY", &self.key)], false) {
            Ok(s) => *self.events.borrow_mut() = Some(s),
            Err(e) => host::log("info", &format!("UniFi Protect events not heard ({e:?}): motion is not followed")),
        }
    }

    /// An event of the console: motion begins or ends, a visitor rings.
    pub fn heard(&self, data: &[u8]) {
        let Ok(v) = serde_json::from_slice::<Value>(data) else { return };
        let item = &v["item"];
        let Some(id) = item["id"].as_str() else { return };
        let now = host::now();
        if item["end"].as_i64().is_some() {
            if self.open.borrow_mut().remove(id).is_some() {
                host::changed();
            }
            return;
        }
        if v["type"] != "add" {
            // An update that tells more (the kinds seen): the last event says it.
            let kind = event_kind(item).or_else(|| item["smartDetectTypes"][0].as_str().map(|t| if t == "licensePlate" { "vehicle".into() } else { t.to_string() }));
            if let (Some((camera, ..)), Some(kind)) = (self.open.borrow().get(id).cloned(), kind) {
                self.last.borrow_mut().insert(camera, (kind, now));
            }
            return;
        }
        let (Some(camera), Some(kind)) = (item["device"].as_str(), event_kind(item)) else { return };
        let at = item["start"].as_i64().map_or(now, |ms| ms / 1000);
        self.last.borrow_mut().insert(camera.to_string(), (kind.clone(), at));
        if kind == "ring" {
            host::pressed(&format!("cam-{camera}"), 1, "single");
        } else {
            self.open.borrow_mut().insert(id.to_string(), (camera.to_string(), kind, at));
        }
        host::changed();
    }

    fn moving(&self, camera: &str) -> bool {
        let now = host::now();
        self.open.borrow_mut().retain(|_, (.., at)| now - *at < EVENT_AT_MOST_S);
        self.open.borrow().values().any(|(c, ..)| c == camera)
    }
}

impl Driver for Protect {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("l'adresse de la console UniFi est requise".into()))?;
        let key = secret
            .as_ref()
            .and_then(|s| s["api_key"].as_str())
            .or(config["api_key"].as_str())
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .ok_or_else(|| Error::Invalid("la clé d'API de la console UniFi est requise (UniFi OS › Paramètres › Control Plane › Intégrations)".into()))?;
        let device_id = config["device_id"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string);
        Ok(Protect {
            host: host.trim_start_matches("https://").trim_end_matches('/').to_string(),
            key: key.to_string(),
            device_id,
            events: RefCell::default(),
            open: RefCell::default(),
            last: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.get("/meta/info")?;
        let nvr = self.list("nvrs").into_iter().next();
        let identity = nvr.as_ref().and_then(|n| n["id"].as_str()).map(str::to_string);
        if let (Some(expected), Some(found)) = (&self.device_id, &identity) {
            if expected != found {
                return Err(Error::Unreachable(format!("{} is now another UniFi console: its address changed", self.host)));
            }
        }
        let mut devices: Vec<DeviceInfo> = vec![];
        for c in self.cameras()? {
            let Some(id) = c["id"].as_str() else { continue };
            let name = c["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("Caméra UniFi").to_string();
            let traits: &[&str] = if doorbell(&c) { &["camera@1", "button@1"] } else { &["camera@1"] };
            devices.push(device(format!("cam-{id}"), "camera", traits, name));
        }
        for l in self.list("lights") {
            let Some(id) = l["id"].as_str() else { continue };
            let name = l["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("Projecteur UniFi");
            devices.push(device(format!("light-{id}"), "sensor", &["sensor.motion@1"], format!("{name} – détecteur")));
        }
        for s in self.list("sensors") {
            let Some(id) = s["id"].as_str() else { continue };
            let name = s["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("Capteur UniFi").to_string();
            let mut traits = vec![];
            if s["stats"].as_object().is_some_and(|o| o.values().any(|m| m["value"].is_number())) {
                traits.push("environment.sensor@1");
            }
            if s["isOpened"].is_boolean() {
                traits.push("sensor.contact@1");
            }
            if s["motionSettings"]["isEnabled"] == true {
                traits.push("sensor.motion@1");
            }
            if s["mountType"] == "leak" || s["leakSettings"]["isInternalEnabled"] == true {
                traits.push("sensor.leak@1");
            }
            if !traits.is_empty() {
                devices.push(device(format!("sensor-{id}"), "sensor", &traits, name));
            }
        }
        Ok(Described {
            model: format!("UniFi Protect{}", nvr.as_ref().and_then(|n| n["name"].as_str()).map(|n| format!(" · {n}")).unwrap_or_default()),
            firmware: info["applicationVersion"].as_str().map(str::to_string),
            identity: identity.map(|i| format!("unifi-protect-{i}")),
            devices,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let cameras = self.cameras()?;
        self.listen();
        let now = host::now();
        let state = |v: Value| v.as_object().cloned().unwrap_or_default();
        let mut out = vec![];
        for c in &cameras {
            let Some(id) = c["id"].as_str() else { continue };
            let mut s = state(json!({
                "online": c["state"] == "CONNECTED",
                "motion": self.moving(id),
                // The picture is that of now: a new one every minute.
                "image_at": now - now % 60,
                "live": c["state"] == "CONNECTED",
            }));
            if let Some((kind, at)) = self.last.borrow().get(id) {
                s.insert("last_event".into(), json!(kind));
                s.insert("last_event_at".into(), json!(at));
            }
            if doorbell(c) {
                s.insert("buttons".into(), json!(1));
            }
            out.push((format!("cam-{id}"), s));
        }
        for l in self.list("lights") {
            let Some(id) = l["id"].as_str() else { continue };
            out.push((format!("light-{id}"), state(json!({"motion": l["isPirMotionDetected"] == true}))));
        }
        for x in self.list("sensors") {
            let Some(id) = x["id"].as_str() else { continue };
            let mut s = State::new();
            let metric = |k: &str| x["stats"][k]["value"].as_f64();
            if let Some(t) = metric("temperature") {
                s.insert("temperature".into(), json!((t * 10.0).round() / 10.0));
            }
            if let Some(h) = metric("humidity") {
                s.insert("humidity".into(), json!(h.round()));
            }
            if let Some(l) = metric("light") {
                s.insert("illuminance".into(), json!(l.round()));
            }
            if let Some(o) = x["isOpened"].as_bool() {
                s.insert("open".into(), json!(o));
            }
            if x["motionSettings"]["isEnabled"] == true {
                s.insert("motion".into(), json!(x["isMotionDetected"] == true));
            }
            if x["mountType"] == "leak" || x["leakSettings"]["isInternalEnabled"] == true {
                // A leak is told by its time; it is over once the sensor is dry again (no more time).
                s.insert("leak".into(), json!(x["leakDetectedAt"].is_number() || x["externalLeakDetectedAt"].is_number()));
            }
            if let Some(b) = x["batteryStatus"]["percentage"].as_f64() {
                s.insert("battery".into(), json!(b));
            }
            if !s.is_empty() {
                out.push((format!("sensor-{id}"), s));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn live_stream(config: Value, secret: Option<Value>, reference: &str) -> Result<Value> {
        let id = reference.strip_prefix("cam-").ok_or_else(|| Error::Unsupported("not a camera".into()))?;
        let protect = Protect::open(config, secret)?;
        // Only a camera of this console.
        if !protect.cameras()?.iter().any(|c| c["id"].as_str() == Some(id)) {
            return Err(Error::Invalid(format!("{reference}: unknown camera")));
        }
        Ok(json!({"url": protect.rtsp(id)?}))
    }

    fn picture(&self, reference: &str) -> Result<Picture> {
        let id = reference.strip_prefix("cam-").ok_or_else(|| Error::Unsupported("not a camera".into()))?;
        let a = host::request_insecure("GET", &format!("{}/cameras/{id}/snapshot?highQuality=false", self.base()), &[("X-API-KEY", &self.key)], None, 15_000)?;
        match a.status {
            200 if a.body.starts_with(b"\xff\xd8") => Ok(Picture { data: a.body, media_type: "image/jpeg".into() }),
            200 if a.body.starts_with(b"\x89PNG") => Ok(Picture { data: a.body, media_type: "image/png".into() }),
            401 | 403 => Err(refused()),
            s => Err(Error::Unreachable(format!("UniFi Protect: no picture (HTTP {s})"))),
        }
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if Some(subscription) == *self.events.borrow() {
            self.heard(data);
        }
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        // Without the key the integration API answers 401: a UniFi console with Protect.
        let a = host::request_insecure("GET", &format!("https://{host_}/proxy/protect/integration/v1/meta/info"), &[], None, 2_500).ok()?;
        let unifi = a.headers.iter().any(|h| h.name.eq_ignore_ascii_case("x-csrf-token") || (h.name.eq_ignore_ascii_case("set-cookie") && h.value.contains("TOKEN")));
        (a.status == 401 && unifi).then(|| Found {
            model: "UniFi Protect".into(),
            note: Some("créez une clé d'API dans UniFi OS › Paramètres › Control Plane › Intégrations".into()),
            ..Found::default()
        })
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.get("/meta/info")?;
        Ok(json!({
            "version": info["applicationVersion"],
            "cameras": self.cameras()?.len(),
            "lights": self.list("lights").len(),
            "sensors": self.list("sensors").len(),
            "events_heard": self.events.borrow().is_some(),
        }))
    }
}

module!(Protect);
