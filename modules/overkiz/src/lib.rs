//! Overkiz boxes (Rexel Energeasy Connect V2, V3, Ambiance V3, Rail DIN), through their local API:
//! `https://<box>:8443/enduser-mobile-web/1/enduserAPI`, with a token made in the box's app, over
//! the box's own certificate. The original Energeasy Connect (V1) has no local API.
//!
//! - `GET setup/devices`: every device of the box and its states, at start and every 10 minutes;
//! - `POST events/register`, then `POST events/{id}/fetch` at each reading: what changed since;
//!   a listener the box forgot (restarted, unused for a while) is registered again;
//! - `POST exec/apply`: the commands.
//!
//! The box is a device of its own (`gateway@1`, reference `box`); its devices are named after their
//! `deviceURL` (`io://<box>/<id>` → `io/<id>`). Shutters, lights and plugs are translated; what is
//! not (remotes, the box's radios, Zigbee nodes whose function the local API does not give) is
//! listed by the diagnostic.

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Found, Map, Result, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const API: &str = "/enduser-mobile-web/1/enduserAPI";
pub const PORT: u16 = 8443;
const TIMEOUT_MS: u32 = 10_000;
/// Everything is read again this often, in case an event was missed.
const FULL_EVERY_S: i64 = 600;
pub const BOX: &str = "box";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Cover,
    Light,
    Relay,
}

impl Kind {
    pub fn trait_name(self) -> &'static str {
        match self {
            Kind::Cover => "cover.position",
            Kind::Light => "light",
            Kind::Relay => "switch.relay",
        }
    }
}

fn commands(d: &Value) -> Vec<&str> {
    d["definition"]["commands"].as_array().into_iter().flatten().filter_map(|c| c["commandName"].as_str()).collect()
}

fn declares(d: &Value, state: &str) -> bool {
    d["definition"]["states"].as_array().into_iter().flatten().any(|s| s["name"] == state)
}

/// What a device of the box becomes in Breezone, from its class and what it can do.
pub fn kind_of(d: &Value) -> Option<Kind> {
    let ui = d["definition"]["uiClass"].as_str()?;
    let cmds = commands(d);
    let can = |c: &str| cmds.contains(&c);
    match ui {
        "RollerShutter" | "ExteriorScreen" | "Screen" | "Window" | "Shutter" | "ExteriorVenetianBlind" | "VenetianBlind"
            if can("setClosure") && declares(d, "core:ClosureState") =>
        {
            Some(Kind::Cover)
        }
        "Light" if can("on") && can("off") && declares(d, "core:OnOffState") => Some(Kind::Light),
        "OnOff" if can("on") && can("off") && declares(d, "core:OnOffState") => Some(Kind::Relay),
        _ => None,
    }
}

/// `io://1234-5678-9012/4567890` → `io/4567890`; a part of a device (`…#2`) → `…/2`.
pub fn reference_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let (_, id) = rest.split_once('/')?;
    if scheme.is_empty() || id.is_empty() {
        return None;
    }
    Some(format!("{scheme}/{}", id.replace('#', "/")))
}

/// A state as the box gives it, typed: events carry their values as text.
fn typed(s: &Value) -> Value {
    let v = &s["value"];
    match (s["type"].as_i64(), v.as_str()) {
        (Some(1), Some(t)) => t.trim().parse::<i64>().map(Value::from).unwrap_or(Value::Null),
        (Some(2), Some(t)) => t.trim().parse::<f64>().ok().map(Value::from).unwrap_or(Value::Null),
        (Some(6), Some(t)) => Value::Bool(t.trim() == "true"),
        (Some(10 | 11), Some(t)) => serde_json::from_str(t).unwrap_or(Value::Null),
        _ => v.clone(),
    }
}

/// A device of the box, as last read.
#[derive(Debug, Clone)]
struct Kept {
    url: String,
    reference: String,
    kind: Option<Kind>,
    name: String,
    ui: String,
    controllable: String,
    dimmable: bool,
    available: bool,
    states: Map<String, Value>,
}

impl Kept {
    fn of(d: &Value) -> Option<Kept> {
        let url = d["deviceURL"].as_str()?.to_string();
        let reference = reference_of(&url)?;
        let kind = kind_of(d);
        let states = d["states"].as_array().into_iter().flatten().filter_map(|s| Some((s["name"].as_str()?.to_string(), typed(s)))).collect();
        Some(Kept {
            reference,
            kind,
            name: d["label"].as_str().filter(|l| !l.trim().is_empty()).unwrap_or(&url).to_string(),
            ui: d["definition"]["uiClass"].as_str().unwrap_or_default().to_string(),
            controllable: d["controllableName"].as_str().unwrap_or_default().to_string(),
            dimmable: kind == Some(Kind::Light) && commands(d).contains(&"setIntensity") && declares(d, "core:LightIntensityState"),
            available: d["available"].as_bool().unwrap_or(true),
            states,
            url,
        })
    }

    fn reachable(&self) -> bool {
        self.available && self.states.get("core:StatusState").and_then(Value::as_str) != Some("unavailable")
    }

    /// Its state in Breezone, once the box has given what its traits need.
    fn state(&self) -> Option<State> {
        let mut s = Map::new();
        match self.kind? {
            Kind::Cover => {
                // Overkiz counts how closed it is; Breezone how open.
                let closure = self.states.get("core:ClosureState").and_then(Value::as_f64)?;
                s.insert("position".into(), json!((100.0 - closure).round().clamp(0.0, 100.0) as i64));
                s.insert("stoppable".into(), json!(true));
            }
            kind @ (Kind::Light | Kind::Relay) => {
                let on = self.states.get("core:OnOffState").and_then(Value::as_str)? == "on";
                s.insert("on".into(), json!(on));
                if kind == Kind::Light {
                    if let Some(b) = self.states.get("core:LightIntensityState").and_then(Value::as_f64).filter(|_| self.dimmable) {
                        s.insert("brightness".into(), json!(b.round().clamp(0.0, 100.0) as i64));
                    }
                    s.insert("reachable".into(), json!(self.reachable()));
                }
            }
        }
        Some(s)
    }
}

/// `https://<host>:8443`, from an address as typed (an IP, `<PIN>.local`, a port maybe).
pub fn base_of(host_: &str) -> Option<String> {
    let h = host_.trim().trim_end_matches('/');
    let h = h.strip_prefix("https://").unwrap_or(h);
    if h.is_empty() || h.len() > 253 || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']')) {
        return None;
    }
    let has_port = h.rsplit_once(':').is_some_and(|(a, p)| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && !a.ends_with(':'));
    Some(if has_port { format!("https://{h}") } else { format!("https://{h}:{PORT}") })
}

fn command(name: &str, parameters: Value) -> Value {
    json!({"name": name, "parameters": parameters})
}

pub struct Overkiz {
    base: String,
    token: String,
    devices: RefCell<Vec<Kept>>,
    listener: RefCell<Option<String>>,
    read_at: Cell<i64>,
}

impl Overkiz {
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let url = format!("{}{API}{path}", self.base);
        let auth = format!("Bearer {}", self.token);
        let text = body.map(Value::to_string);
        let mut headers = vec![("Authorization", auth.as_str()), ("Accept", "application/json")];
        if text.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        let a = host::request_insecure(method, &url, &headers, text.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        match a.status {
            200..=299 if a.body.is_empty() => Ok(Value::Null),
            200..=299 => a.json(),
            401 | 403 => Err(Error::Invalid("la box refuse le jeton de l'API locale : générez-en un autre dans l'app de la box".into())),
            s => {
                let detail: String = String::from_utf8_lossy(&a.body).chars().take(200).collect();
                Err(Error::Unreachable(format!("box Overkiz : HTTP {s} sur {path} : {detail}")))
            }
        }
    }

    /// Reads every device again.
    fn read_all(&self) -> Result<()> {
        let list = self.call("GET", "/setup/devices", None)?;
        let list = list.as_array().ok_or_else(|| Error::Invalid("box Overkiz : setup/devices n'est pas une liste".into()))?;
        *self.devices.borrow_mut() = list.iter().filter_map(Kept::of).collect();
        self.read_at.set(host::now());
        Ok(())
    }

    /// Applies events; true when devices came or went (everything is then read again).
    fn apply(&self, events: &Value) -> bool {
        let mut again = false;
        let mut devices = self.devices.borrow_mut();
        for e in events.as_array().into_iter().flatten() {
            let url = e["deviceURL"].as_str().unwrap_or_default();
            let kept = devices.iter_mut().find(|k| k.url == url);
            match (e["name"].as_str().unwrap_or_default(), kept) {
                ("DeviceStateChangedEvent", Some(k)) => {
                    for s in e["deviceStates"].as_array().into_iter().flatten() {
                        if let Some(name) = s["name"].as_str() {
                            k.states.insert(name.to_string(), typed(s));
                        }
                    }
                }
                ("DeviceAvailableEvent", Some(k)) => k.available = true,
                ("DeviceUnavailableEvent" | "DeviceDisabledEvent", Some(k)) => k.available = false,
                ("DeviceStateChangedEvent" | "DeviceAvailableEvent", None) | ("DeviceCreatedEvent" | "DeviceRemovedEvent" | "DeviceUpdatedEvent", _) => again = true,
                _ => {}
            }
        }
        again
    }

    /// Brings the devices up to date: the events since the last reading, everything now and then.
    fn refresh(&self) -> Result<()> {
        let mut again = self.devices.borrow().is_empty() || host::now() - self.read_at.get() >= FULL_EVERY_S;
        let listener = self.listener.borrow().clone();
        match listener {
            // Fetched even before reading everything: events left waiting would bring back older values.
            Some(id) => match self.call("POST", &format!("/events/{id}/fetch"), None) {
                Ok(events) => again |= self.apply(&events),
                Err(Error::Invalid(m)) => return Err(Error::Invalid(m)),
                Err(e) => {
                    host::log("info", &format!("event listener lost, registered again: {e:?}"));
                    *self.listener.borrow_mut() = None;
                    again = true;
                }
            },
            None => again = true,
        }
        if self.listener.borrow().is_none() {
            // Registered before reading everything, so that nothing is missed in between.
            match self.call("POST", "/events/register", None) {
                Ok(v) => *self.listener.borrow_mut() = v["id"].as_str().map(str::to_string),
                Err(Error::Invalid(m)) => return Err(Error::Invalid(m)),
                Err(e) => host::log("info", &format!("events not registered, everything read each time: {e:?}")),
            }
        }
        if again {
            self.read_all()?;
        }
        Ok(())
    }

    fn box_state(&self) -> State {
        let devices = self.devices.borrow();
        let translated: Vec<&Kept> = devices.iter().filter(|k| k.kind.is_some()).collect();
        let online = devices
            .iter()
            .filter(|k| k.controllable.starts_with("internal:Pod"))
            .find_map(|k| k.states.get("core:ConnectivityState").and_then(Value::as_str))
            .is_none_or(|c| c != "offline");
        let mut s = Map::new();
        s.insert("online".into(), json!(online));
        s.insert("devices".into(), json!(translated.len()));
        s.insert("unavailable".into(), json!(translated.iter().filter(|k| !k.reachable()).count()));
        s
    }
}

impl Driver for Overkiz {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("l'adresse de la box est requise".into()))?;
        let base = base_of(host_).ok_or_else(|| Error::Invalid("adresse de la box invalide".into()))?;
        let token = secret
            .as_ref()
            .and_then(|s| s["token"].as_str().or(s.as_str()))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| Error::Invalid("le jeton de l'API locale est requis (app de la box › Réglages › Ma maison › Maintenance › la box › API locale)".into()))?
            .to_string();
        Ok(Overkiz { base, token, devices: RefCell::new(vec![]), listener: RefCell::new(None), read_at: Cell::new(0) })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let gateways = self.call("GET", "/setup/gateways", None).unwrap_or(Value::Null);
        let gateway = &gateways[0];
        let devices = self.devices.borrow();
        let name =
            devices.iter().find(|k| k.controllable.starts_with("internal:Pod")).map(|k| k.name.clone()).filter(|n| !n.contains("://")).unwrap_or_else(|| "Box Overkiz".into());
        let mut list = vec![device(BOX, "gateway", &["gateway@1"], name)];
        list.extend(devices.iter().filter_map(|k| {
            let t = k.kind?.trait_name();
            Some(device(k.reference.clone(), t, &[&format!("{t}@1")], k.name.clone()))
        }));
        Ok(Described {
            model: "Box Overkiz".into(),
            firmware: gateway["connectivity"]["protocolVersion"].as_str().map(str::to_string),
            identity: gateway["gatewayId"].as_str().map(str::to_string),
            devices: list,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        let mut out = vec![(BOX.to_string(), self.box_state())];
        out.extend(self.devices.borrow().iter().filter_map(|k| Some((k.reference.clone(), k.state()?))));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (url, kind, dimmable) = {
            let devices = self.devices.borrow();
            let k = devices.iter().find(|k| k.reference == reference && k.kind.is_some()).ok_or_else(|| Error::Invalid(format!("{reference} : inconnu de la box")))?;
            (k.url.clone(), k.kind.unwrap_or(Kind::Relay), k.dimmable)
        };
        let int = |name: &str| params.get(name).and_then(Value::as_f64).map(|v| v.round() as i64);
        let on = params.get("on").and_then(Value::as_bool);
        let brightness = int("brightness").filter(|_| dimmable).map(|b| b.clamp(1, 100));
        let commands = match (kind, trait_name, action) {
            (Kind::Cover, "cover.position", "set") => {
                let p = int("position").ok_or_else(|| Error::Invalid("position manquante".into()))?.clamp(0, 100);
                vec![command("setClosure", json!([100 - p]))]
            }
            (Kind::Cover, "cover.position", "stop") => vec![command("stop", json!([]))],
            (Kind::Light, "light", "set") | (Kind::Relay, "switch.relay", "set") => match (on, brightness) {
                (Some(false), _) => vec![command("off", json!([]))],
                (_, Some(b)) => vec![command("setIntensity", json!([b]))],
                (Some(true), None) => vec![command("on", json!([]))],
                (None, None) => return Err(Error::Invalid("rien à régler".into())),
            },
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        self.call("POST", "/exec/apply", Some(&json!({"label": "Breezone", "actions": [{"deviceURL": url, "commands": commands}]})))?;
        // A light shows what was asked at once; a shutter, where it is once the box tells.
        if kind != Kind::Cover {
            if let Some(k) = self.devices.borrow_mut().iter_mut().find(|k| k.url == url) {
                k.states.insert("core:OnOffState".into(), json!(if on == Some(false) { "off" } else { "on" }));
                if let (Some(b), true) = (brightness, on != Some(false)) {
                    k.states.insert("core:LightIntensityState".into(), json!(b));
                }
            }
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let devices = self.devices.borrow();
        let mut translated: BTreeMap<&str, u32> = BTreeMap::new();
        let mut ignored: BTreeMap<String, u32> = BTreeMap::new();
        for k in devices.iter() {
            match k.kind {
                Some(kind) => *translated.entry(kind.trait_name()).or_default() += 1,
                None => *ignored.entry(format!("{} ({})", k.ui, k.controllable)).or_default() += 1,
            }
        }
        let unavailable: Vec<&str> = devices.iter().filter(|k| k.kind.is_some() && !k.reachable()).map(|k| k.reference.as_str()).collect();
        Ok(json!({"translated": translated, "ignored": ignored, "unavailable": unavailable, "events": self.listener.borrow().is_some(), "read_at": self.read_at.get()}))
    }

    fn close(&self) {
        if let Some(id) = self.listener.borrow_mut().take() {
            let _ = self.call("POST", &format!("/events/{id}/unregister"), None);
        }
    }

    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        let a = announced?;
        let txt = |k: &str| a["txt"][k].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
        Some(Found {
            model: "Box Overkiz".into(),
            note: Some("jeton de l'API locale requis : app de la box › Réglages › Ma maison › Maintenance › la box › API locale".into()),
            device_id: txt("gateway_pin"),
            firmware: txt("fw_version"),
            port: Some(a["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(PORT)),
            ..Found::default()
        })
    }
}

module!(Overkiz);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::{host::Answer, testing};

    const MANIFEST: &str = include_str!("../manifest.json");

    fn cmds(names: &[&str]) -> Value {
        json!(names.iter().map(|n| json!({"commandName": n, "nparams": 0})).collect::<Vec<_>>())
    }

    fn decl(names: &[&str]) -> Value {
        json!(names.iter().map(|n| json!({"name": n})).collect::<Vec<_>>())
    }

    /// A box like an Ambiance V3: a shutter, a light, a dimmer, a remote, a Zigbee node, the box.
    fn devices() -> Value {
        json!([
            {"deviceURL": "io://1234-5678-9012/111", "label": "Volet salon", "available": true, "controllableName": "io:MicroModuleRollerShutterSomfyIOComponent",
             "definition": {"uiClass": "RollerShutter", "commands": cmds(&["open", "close", "stop", "my", "setClosure"]), "states": decl(&["core:ClosureState", "core:StatusState"])},
             "states": [{"name": "core:ClosureState", "type": 1, "value": 30}, {"name": "core:StatusState", "type": 3, "value": "available"}]},
            {"deviceURL": "io://1234-5678-9012/222", "label": "Plafonnier", "available": true, "controllableName": "io:LightMicroModuleSomfyIOComponent",
             "definition": {"uiClass": "Light", "commands": cmds(&["on", "off", "setOnOff", "onWithTimer"]), "states": decl(&["core:OnOffState", "core:StatusState"])},
             "states": [{"name": "core:OnOffState", "type": 3, "value": "off"}, {"name": "core:StatusState", "type": 3, "value": "available"}]},
            {"deviceURL": "io://1234-5678-9012/333", "label": "Applique", "available": true, "controllableName": "io:DimmableLightIOComponent",
             "definition": {"uiClass": "Light", "commands": cmds(&["on", "off", "setIntensity"]), "states": decl(&["core:OnOffState", "core:LightIntensityState"])},
             "states": [{"name": "core:OnOffState", "type": 3, "value": "on"}, {"name": "core:LightIntensityState", "type": 1, "value": 40}]},
            {"deviceURL": "io://1234-5678-9012/444", "label": "Télécommande", "available": true, "controllableName": "io:IORemoteController",
             "definition": {"uiClass": "RemoteController", "commands": [], "states": decl(&["io:OneWayControllerButtonState"])}, "states": []},
            {"deviceURL": "zigbee://1234-5678-9012/555", "label": "Nœud", "available": true, "controllableName": "zigbee:ZigbeeNetworkNode",
             "definition": {"uiClass": "NetworkComponent", "commands": [], "states": []}, "states": []},
            {"deviceURL": "internal://1234-5678-9012/pod/0", "label": "Ambiance", "available": true, "controllableName": "internal:PodV3Component",
             "definition": {"uiClass": "Pod", "commands": [], "states": decl(&["core:ConnectivityState"])},
             "states": [{"name": "core:ConnectivityState", "type": 3, "value": "online"}]}
        ])
    }

    fn the_box() -> Overkiz {
        testing::reset();
        testing::answer_json("GET", "/setup/devices", &devices());
        testing::answer_json("GET", "/setup/gateways", &json!([{"gatewayId": "1234-5678-9012", "connectivity": {"status": "OK", "protocolVersion": "2026.5.3-5"}}]));
        testing::answer_json("POST", "/events/register", &json!({"id": "listener-1"}));
        testing::answer_json("POST", "/events/listener-1/fetch", &json!([]));
        testing::open(json!({"host": "192.168.1.80"}), Some(json!({"token": "jeton"})))
    }

    #[test]
    fn the_box_its_shutters_and_lights() {
        let b = the_box();
        let s = testing::check(&b, MANIFEST);
        let d = b.describe().unwrap();
        let refs: Vec<(&str, &str)> = d.devices.iter().map(|x| (x.reference.as_str(), x.kind.as_str())).collect();
        assert_eq!(refs, vec![("box", "gateway"), ("io/111", "cover.position"), ("io/222", "light"), ("io/333", "light")]);
        assert_eq!(d.devices[0].name, "Ambiance");
        assert_eq!((d.firmware.as_deref(), d.identity.as_deref()), (Some("2026.5.3-5"), Some("1234-5678-9012")));
        // Closed at 30 % is open at 70 %.
        assert_eq!(s["io/111"]["position"], 70);
        assert_eq!((s["io/222"]["on"].clone(), s["io/222"].get("brightness")), (json!(false), None));
        assert_eq!((s["io/333"]["on"].clone(), s["io/333"]["brightness"].clone()), (json!(true), json!(40)));
        assert_eq!((s["box"]["online"].clone(), s["box"]["devices"].clone(), s["box"]["unavailable"].clone()), (json!(true), json!(3), json!(0)));
        assert!(testing::requests().iter().all(|r| r.contains("https://192.168.1.80:8443/enduser-mobile-web/1/enduserAPI/")));
        let diag = b.diagnostic().unwrap();
        assert_eq!(diag["ignored"]["RemoteController (io:IORemoteController)"], 1);
        assert_eq!(diag["translated"]["light"], 2);
    }

    #[test]
    fn events_bring_the_changes_without_reading_everything() {
        let b = the_box();
        b.read().unwrap();
        testing::answer_json(
            "POST",
            "/events/listener-1/fetch",
            &json!([
                {"name": "DeviceStateChangedEvent", "deviceURL": "io://1234-5678-9012/111", "deviceStates": [{"name": "core:ClosureState", "type": 1, "value": "100"}]},
                {"name": "DeviceStateChangedEvent", "deviceURL": "io://1234-5678-9012/222", "deviceStates": [{"name": "core:OnOffState", "type": 3, "value": "on"}]},
                {"name": "DeviceUnavailableEvent", "deviceURL": "io://1234-5678-9012/333"},
                {"name": "ExecutionStateChangedEvent", "execId": "x"}
            ]),
        );
        let before = testing::requests().iter().filter(|r| r.contains("/setup/devices")).count();
        let s: BTreeMap<String, State> = b.read().unwrap().into_iter().collect();
        assert_eq!(testing::requests().iter().filter(|r| r.contains("/setup/devices")).count(), before, "nothing read again");
        assert_eq!(s["io/111"]["position"], 0);
        assert_eq!(s["io/222"]["on"], true);
        assert_eq!(s["io/333"]["reachable"], false);
        assert_eq!(s["box"]["unavailable"], 1);
    }

    #[test]
    fn a_listener_the_box_forgot_is_registered_again() {
        let b = the_box();
        b.read().unwrap();
        testing::answer("POST", "/events/listener-1/fetch", 400, r#"{"errorCode":"UNSPECIFIED_ERROR","error":"No registered event listener"}"#);
        testing::answer_json("POST", "/events/register", &json!({"id": "listener-2"}));
        testing::answer_json("POST", "/events/listener-2/fetch", &json!([]));
        b.read().unwrap();
        b.read().unwrap();
        assert!(testing::requests().iter().any(|r| r.ends_with("/events/listener-2/fetch")));
        assert_eq!(b.diagnostic().unwrap()["events"], true);
    }

    #[test]
    fn a_new_device_reads_everything_again() {
        let b = the_box();
        b.read().unwrap();
        testing::answer_json("POST", "/events/listener-1/fetch", &json!([{"name": "DeviceCreatedEvent", "deviceURL": "io://1234-5678-9012/666"}]));
        let before = testing::requests().iter().filter(|r| r.contains("/setup/devices")).count();
        b.read().unwrap();
        assert_eq!(testing::requests().iter().filter(|r| r.contains("/setup/devices")).count(), before + 1);
    }

    #[test]
    fn a_refused_token_says_so() {
        testing::reset();
        testing::answer("POST", "/events/register", 401, "");
        testing::answer("GET", "/setup/devices", 401, "");
        let b: Overkiz = testing::open(json!({"host": "1234-5678-9012.local"}), Some(json!({"token": "vieux"})));
        assert!(matches!(b.read(), Err(Error::Invalid(m)) if m.contains("jeton")));
        assert!(Overkiz::open(json!({"host": "192.168.1.80"}), None).is_err());
    }

    fn sent() -> std::rc::Rc<RefCell<Vec<Value>>> {
        let sent = std::rc::Rc::new(RefCell::new(vec![]));
        let keep = sent.clone();
        testing::respond("POST", "/exec/apply", move |headers, body| {
            assert!(headers.contains(&("Authorization", "Bearer jeton")));
            let v: Value = serde_json::from_slice(body).unwrap();
            keep.borrow_mut().push(v["actions"][0].clone());
            Answer { status: 200, headers: vec![], body: br#"{"execId":"e"}"#.to_vec() }
        });
        sent
    }

    fn params(v: Value) -> State {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn commands_go_to_the_box() {
        let b = the_box();
        b.read().unwrap();
        let sent = sent();
        b.act("io/111", "cover.position", "set", &params(json!({"position": 100}))).unwrap();
        b.act("io/111", "cover.position", "set", &params(json!({"position": 25}))).unwrap();
        b.act("io/111", "cover.position", "stop", &Map::new()).unwrap();
        b.act("io/222", "light", "set", &params(json!({"on": true}))).unwrap();
        b.act("io/333", "light", "set", &params(json!({"on": true, "brightness": 60}))).unwrap();
        b.act("io/333", "light", "set", &params(json!({"on": false}))).unwrap();
        let got: Vec<(String, Value)> = sent.borrow().iter().map(|a| (a["deviceURL"].as_str().unwrap().to_string(), a["commands"][0].clone())).collect();
        let want = [
            ("io://1234-5678-9012/111", json!({"name": "setClosure", "parameters": [0]})),
            ("io://1234-5678-9012/111", json!({"name": "setClosure", "parameters": [75]})),
            ("io://1234-5678-9012/111", json!({"name": "stop", "parameters": []})),
            ("io://1234-5678-9012/222", json!({"name": "on", "parameters": []})),
            ("io://1234-5678-9012/333", json!({"name": "setIntensity", "parameters": [60]})),
            ("io://1234-5678-9012/333", json!({"name": "off", "parameters": []})),
        ];
        assert_eq!(got, want.map(|(u, c)| (u.to_string(), c)));
        let s: BTreeMap<String, State> = b.read().unwrap().into_iter().collect();
        assert_eq!(s["io/222"]["on"], true, "shown at once");
        assert!(b.act("io/444", "switch.relay", "set", &params(json!({"on": true}))).is_err(), "a remote is not driven");
    }

    #[test]
    fn addresses_and_references() {
        assert_eq!(base_of("192.168.1.80").as_deref(), Some("https://192.168.1.80:8443"));
        assert_eq!(base_of("1234-5678-9012.local:8443").as_deref(), Some("https://1234-5678-9012.local:8443"));
        assert_eq!(base_of("https://box.local/").as_deref(), Some("https://box.local:8443"));
        assert_eq!(base_of("box local"), None);
        assert_eq!(reference_of("io://1234-5678-9012/4567890").as_deref(), Some("io/4567890"));
        assert_eq!(reference_of("zigbee://1234-5678-9012/12345/1#2").as_deref(), Some("zigbee/12345/1/2"));
        assert_eq!(reference_of("nothing"), None);
    }

    #[test]
    fn found_by_its_announce() {
        let a = json!({"service": "_kizboxdev._tcp", "name": "gateway-1234-5678-9012", "port": 8443, "txt": {"gateway_pin": "1234-5678-9012", "fw_version": "2026.5.3-5", "api_version": "1"}});
        let f = Overkiz::identify("192.168.1.80", Some(&a)).unwrap();
        assert_eq!((f.device_id.as_deref(), f.firmware.as_deref(), f.port), (Some("1234-5678-9012"), Some("2026.5.3-5"), Some(8443)));
        assert!(Overkiz::identify("192.168.1.80", None).is_none());
    }
}
