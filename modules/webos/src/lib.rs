//! LG webOS TVs (2014 and later), on the local network: the « second screen » API of the TV
//! (SSAP), JSON over a WebSocket (`wss://tv:3001`, or `ws://tv:3000` on older ones).
//!
//! The TV asks once on its screen whether it lets Breezone in (`pairing: button`): it then gives a
//! key, kept as the source's secret, with which it no longer asks. The registration carries the
//! manifest of LG's own remote app, as every webOS library does (`registration.json`).
//!
//! One device `tv` (`media.tv@1`): power state, volume, input, app, channel, read on each reading;
//! the lists of apps and inputs kept ten minutes. The keys of the remote go through the TV's
//! pointer socket (`getPointerInputSocket`). A TV switched off does not answer: it is shown in
//! standby; it is turned on by Wake-on-LAN, to the MAC address read when it was on.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Paired, PairedSource, Result, State, Value};
use std::cell::{Cell, RefCell};

#[cfg(test)]
mod tests;

const REGISTRATION: &str = include_str!("registration.json");
/// How long an answer of the TV is waited for.
const ANSWER_MS: u32 = 5000;
/// How long the user has to accept Breezone on the TV.
const PROMPT_S: i64 = 25;
/// How long the lists of apps and inputs are kept (s).
const LISTS_FOR: i64 = 600;

/// The keys of `media.tv` sent through the pointer socket, with their webOS name.
const BUTTONS: &[(&str, &str)] = &[
    ("up", "UP"),
    ("down", "DOWN"),
    ("left", "LEFT"),
    ("right", "RIGHT"),
    ("ok", "ENTER"),
    ("back", "BACK"),
    ("home", "HOME"),
    ("menu", "MENU"),
    ("volume_up", "VOLUMEUP"),
    ("volume_down", "VOLUMEDOWN"),
    ("channel_up", "CHANNELUP"),
    ("channel_down", "CHANNELDOWN"),
    ("mute", "MUTE"),
    ("info", "INFO"),
];

/// Host or `host:port` on the local network: letters, digits, dots, dashes, colons.
fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

fn unreachable(what: &str) -> Error {
    Error::Unreachable(what.to_string())
}

/// The registration message, with the key given by the TV the first time.
fn registration(key: Option<&str>) -> String {
    let mut payload: Value = breezone_module_sdk::serde_json::from_str(REGISTRATION).unwrap_or_default();
    if let (Some(k), Some(o)) = (key, payload.as_object_mut()) {
        o.insert("client-key".into(), json!(k));
    }
    json!({"type": "register", "id": "register_0", "payload": payload}).to_string()
}

/// A WebSocket opened with the TV, and registered.
struct Link {
    socket: u32,
    pointer: Option<u32>,
}

/// The apps and inputs of the TV: (id, name shown).
#[derive(Default)]
struct Lists {
    apps: Vec<(String, String)>,
    /// (id, label, app id of the input).
    inputs: Vec<(String, String, String)>,
    at: i64,
}

/// One exchange of requests on a socket, numbered from `next`.
fn call(socket: u32, next: &Cell<u32>, uri: &str, payload: Value) -> Result<Value> {
    let n = next.get() + 1;
    next.set(n);
    let id = format!("b{n}");
    let mut message = json!({"type": "request", "id": id, "uri": format!("ssap://{uri}")});
    if !payload.is_null() {
        message["payload"] = payload;
    }
    host::send(socket, message.to_string().as_bytes())?;
    loop {
        let raw = host::receive(socket, ANSWER_MS)?;
        let Ok(answer) = breezone_module_sdk::serde_json::from_slice::<Value>(&raw) else { continue };
        if answer["id"] != id.as_str() {
            continue;
        }
        let p = answer["payload"].clone();
        if answer["type"] == "error" || p["returnValue"] == false {
            let why = answer["error"].as_str().or(p["errorText"].as_str()).unwrap_or("refused");
            return Err(Error::Invalid(format!("{uri}: {why}")));
        }
        return Ok(p);
    }
}

/// Opens the TV's socket and registers on it: the key given by the TV, or `None` to ask for one
/// (the TV shows its prompt; `wait_s` is how long to wait for the user).
fn open_link(host_: &str, key: Option<&str>, wait_s: i64) -> Result<(u32, String)> {
    let socket = host::subscribe(&format!("wss://{host_}:3001")).or_else(|_| host::subscribe(&format!("ws://{host_}:3000")))?;
    host::send(socket, registration(key).as_bytes())?;
    let until = host::now() + wait_s.max(1);
    loop {
        let left = (until - host::now()).max(1) as u32 * 1000;
        let raw = match host::receive(socket, left.min(30_000)) {
            Ok(r) => r,
            Err(e) => {
                host::unsubscribe(socket);
                return Err(e);
            }
        };
        let Ok(m) = breezone_module_sdk::serde_json::from_slice::<Value>(&raw) else { continue };
        if m["id"] != "register_0" {
            continue;
        }
        match m["type"].as_str() {
            Some("registered") => {
                let given = m["payload"]["client-key"].as_str().map(str::to_string).or(key.map(str::to_string)).unwrap_or_default();
                return Ok((socket, given));
            }
            Some("error") => {
                host::unsubscribe(socket);
                return Err(Error::Invalid(format!("the TV refused Breezone: {}", m["error"].as_str().unwrap_or("?"))));
            }
            // The prompt is on the screen: with a key, the TV no longer knows it.
            _ if key.is_some() && m["payload"]["pairingType"] == "PROMPT" => {
                host::unsubscribe(socket);
                return Err(Error::Invalid("the TV no longer knows Breezone: remove the source and add it again".into()));
            }
            _ => {}
        }
        if host::now() >= until {
            host::unsubscribe(socket);
            return Err(unreachable("timeout"));
        }
    }
}

/// Volume and mute, from `audio/getVolume` (both shapes of the answer).
fn volume_of(v: &Value) -> (Option<i64>, Option<bool>) {
    let s = if v["volumeStatus"].is_object() { &v["volumeStatus"] } else { v };
    (s["volume"].as_i64().map(|x| x.clamp(0, 100)), s["muteStatus"].as_bool().or(s["muted"].as_bool()).or(s["mute"].as_bool()))
}

/// The power state of `getPowerState`: on unless in standby.
fn powered(state: &str) -> bool {
    !matches!(state, "Active Standby" | "Suspend" | "Power Off")
}

pub struct WebOs {
    host: String,
    key: String,
    device_id: Option<String>,
    link: RefCell<Option<Link>>,
    next: Cell<u32>,
    lists: RefCell<Lists>,
    /// What `play_pause` sent last (play when false).
    paused: Cell<bool>,
}

impl WebOs {
    /// The registered socket, opened again when it was lost.
    fn socket(&self) -> Result<u32> {
        if let Some(l) = self.link.borrow().as_ref() {
            return Ok(l.socket);
        }
        let (socket, _) = open_link(&self.host, Some(&self.key), 5)?;
        *self.link.borrow_mut() = Some(Link { socket, pointer: None });
        Ok(socket)
    }

    fn drop_link(&self) {
        if let Some(l) = self.link.borrow_mut().take() {
            host::unsubscribe(l.socket);
            if let Some(p) = l.pointer {
                host::unsubscribe(p);
            }
        }
    }

    fn request(&self, uri: &str, payload: Value) -> Result<Value> {
        let socket = self.socket()?;
        call(socket, &self.next, uri, payload).inspect_err(|e| {
            if matches!(e, Error::Unreachable(_)) {
                self.drop_link();
            }
        })
    }

    /// The pointer socket of the TV, for the keys of the remote.
    fn pointer(&self) -> Result<u32> {
        if let Some(p) = self.link.borrow().as_ref().and_then(|l| l.pointer) {
            return Ok(p);
        }
        let answer = self.request("com.webos.service.networkinput/getPointerInputSocket", Value::Null)?;
        let path = answer["socketPath"].as_str().filter(|p| p.starts_with("ws://") || p.starts_with("wss://")).ok_or_else(|| Error::Invalid("no pointer socket".into()))?;
        // The path names the TV: only towards the address of this source.
        let at = path.split("://").nth(1).and_then(|r| r.split(['/', ':']).next()).unwrap_or_default();
        let ours = self.host.split(':').next().unwrap_or_default();
        if at != ours {
            return Err(Error::Invalid("pointer socket on another address".into()));
        }
        let p = host::subscribe(path)?;
        if let Some(l) = self.link.borrow_mut().as_mut() {
            l.pointer = Some(p);
        }
        Ok(p)
    }

    fn button(&self, name: &str) -> Result<()> {
        let p = self.pointer()?;
        host::send(p, format!("type:button\nname:{name}\n\n").as_bytes()).inspect_err(|_| self.drop_link())
    }

    /// The apps and inputs, asked again after ten minutes.
    fn refresh_lists(&self) -> Result<()> {
        if self.lists.borrow().at + LISTS_FOR > host::now() && self.lists.borrow().at > 0 {
            return Ok(());
        }
        let apps = self.request("com.webos.applicationManager/listLaunchPoints", Value::Null)?;
        let inputs = self.request("tv/getExternalInputList", Value::Null).unwrap_or(Value::Null);
        let mut l = self.lists.borrow_mut();
        l.apps = apps["launchPoints"].as_array().into_iter().flatten().filter_map(|a| Some((a["id"].as_str()?.to_string(), a["title"].as_str()?.to_string()))).collect();
        l.inputs = inputs["devices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| Some((d["id"].as_str()?.to_string(), d["label"].as_str()?.to_string(), d["appId"].as_str().unwrap_or_default().to_string())))
            .collect();
        l.at = host::now();
        Ok(())
    }

    fn state(&self) -> Result<State> {
        let mut s = State::new();
        let power = self.request("com.webos.service.tvpower/power/getPowerState", Value::Null).ok();
        let on = power.as_ref().and_then(|p| p["state"].as_str()).is_none_or(powered);
        s.insert("on".into(), json!(on));
        if !on {
            return Ok(s);
        }
        let (volume, muted) = volume_of(&self.request("audio/getVolume", Value::Null)?);
        if let Some(v) = volume {
            s.insert("volume".into(), json!(v));
        }
        if let Some(m) = muted {
            s.insert("muted".into(), json!(m));
        }
        self.refresh_lists()?;
        let app = self.request("com.webos.applicationManager/getForegroundAppInfo", Value::Null)?;
        let app_id = app["appId"].as_str().unwrap_or_default();
        let lists = self.lists.borrow();
        s.insert("apps".into(), json!(lists.apps.iter().map(|(_, t)| t).collect::<Vec<_>>()));
        s.insert("inputs".into(), json!(lists.inputs.iter().map(|(_, l, _)| l).collect::<Vec<_>>()));
        if let Some((_, label, _)) = lists.inputs.iter().find(|(.., a)| !a.is_empty() && a == app_id) {
            s.insert("input".into(), json!(label));
        } else if let Some((_, title)) = lists.apps.iter().find(|(id, _)| id == app_id) {
            s.insert("app".into(), json!(title));
        }
        drop(lists);
        if app_id == "com.webos.app.livetv" {
            if let Ok(c) = self.request("tv/getCurrentChannel", Value::Null) {
                let number = c["channelNumber"].as_str().unwrap_or_default();
                let name = c["channelName"].as_str().unwrap_or_default();
                let shown = [number, name].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ");
                if !shown.is_empty() {
                    s.insert("channel".into(), json!(shown));
                }
            }
        }
        Ok(s)
    }
}

impl Driver for WebOs {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid TV address".into()));
        }
        // A key of digits only comes as a JSON number.
        let key = match secret {
            Some(Value::String(s)) => s,
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        if key.is_empty() {
            return Err(Error::Invalid("the TV has not let Breezone in yet: add it again".into()));
        }
        let device_id = config["device_id"].as_str().filter(|d| !d.is_empty()).map(str::to_string);
        Ok(WebOs { host: host_, key, device_id, link: RefCell::new(None), next: Cell::new(0), lists: RefCell::new(Lists::default()), paused: Cell::new(false) })
    }

    fn describe(&self) -> Result<Described> {
        let info = match self.request("system/getSystemInfo", Value::Null) {
            Ok(info) => info,
            // Off: what was seen of it before.
            Err(e) => {
                let kept = host::store_get("info").and_then(|b| breezone_module_sdk::serde_json::from_slice::<Value>(&b).ok()).ok_or(e)?;
                return Ok(Described {
                    model: kept["model"].as_str().unwrap_or("LG webOS").to_string(),
                    firmware: None,
                    devices: vec![tv_device(&kept)],
                    identity: kept["id"].as_str().map(str::to_string),
                });
            }
        };
        let sw = self.request("com.webos.service.update/getCurrentSWInformation", Value::Null).unwrap_or(Value::Null);
        let id = sw["device_id"].as_str().map(|m| m.to_ascii_lowercase());
        if let (Some(expected), Some(id)) = (&self.device_id, &id) {
            if expected != id {
                return Err(Error::Invalid(format!("another TV answers at this address ({id}): scan the network again")));
            }
        }
        let model = info["modelName"].as_str().unwrap_or("webOS").to_string();
        // The MAC address the TV is woken on: the link it is connected by.
        let net = self.request("com.webos.service.connectionmanager/getinfo", Value::Null).unwrap_or(Value::Null);
        let mac = ["wiredInfo", "wifiInfo"]
            .iter()
            .map(|k| &net[*k])
            .find(|i| i["state"] == "connected")
            .or(Some(&net["wiredInfo"]))
            .and_then(|i| i["macAddress"].as_str())
            .filter(|m| !m.is_empty())
            .map(str::to_ascii_lowercase);
        let kept = json!({"model": format!("LG {model}"), "id": id, "mac": mac});
        host::store_set("info", Some(kept.to_string().as_bytes()));
        Ok(Described {
            model: format!("LG {model}"),
            firmware: sw["major_ver"].as_str().map(|m| format!("{m}.{}", sw["minor_ver"].as_str().unwrap_or("0"))),
            devices: vec![tv_device(&kept)],
            identity: id,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        // Switched off, the TV does not answer: in standby rather than an error.
        let state = self.state().unwrap_or_else(|_| {
            self.drop_link();
            State::from_iter([("on".to_string(), json!(false))])
        });
        Ok(vec![("tv".into(), state)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if reference != "tv" || trait_name != "media.tv" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        match action {
            "set" => {
                if let Some(on) = params.get("on").and_then(Value::as_bool) {
                    if on {
                        // A TV whose screen only is off answers; in standby it is woken on its MAC
                        // address (« Turn on via Wi-Fi » / « Mobile TV On » in its settings).
                        if self.request("com.webos.service.tvpower/power/turnOnScreen", json!({"standbyMode": "active"})).is_err() {
                            let kept = host::store_get("info").and_then(|b| breezone_module_sdk::serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null);
                            let mac = kept["mac"].as_str().ok_or_else(|| Error::Unsupported("the MAC address of the TV is unknown: turn it on once with its remote".into()))?;
                            self.drop_link();
                            return host::wake_on_lan(mac, Some(&self.host));
                        }
                    } else {
                        self.request("system/turnOff", Value::Null)?;
                        self.drop_link();
                        return Ok(());
                    }
                }
                if let Some(v) = params.get("volume").and_then(Value::as_i64) {
                    self.request("audio/setVolume", json!({"volume": v.clamp(0, 100)}))?;
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    self.request("audio/setMute", json!({"mute": m}))?;
                }
                Ok(())
            }
            "select_input" => {
                let wanted = params.get("input").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`input` is required".into()))?;
                self.refresh_lists()?;
                let id = self.lists.borrow().inputs.iter().find(|(id, label, _)| label == wanted || id == wanted).map(|(id, ..)| id.clone());
                let id = id.ok_or_else(|| Error::Invalid(format!("unknown input {wanted}")))?;
                self.request("tv/switchInput", json!({"inputId": id})).map(|_| ())
            }
            "launch_app" => {
                let wanted = params.get("app").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`app` is required".into()))?;
                self.refresh_lists()?;
                let id = self.lists.borrow().apps.iter().find(|(id, title)| title == wanted || id == wanted).map(|(id, _)| id.clone());
                let id = id.ok_or_else(|| Error::Invalid(format!("unknown app {wanted}")))?;
                self.request("com.webos.applicationManager/launch", json!({"id": id})).map(|_| ())
            }
            "key" => {
                let key = params.get("key").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`key` is required".into()))?;
                if key == "play_pause" {
                    let pause = !self.paused.get();
                    self.request(if pause { "media.controls/pause" } else { "media.controls/play" }, Value::Null)?;
                    self.paused.set(pause);
                    return Ok(());
                }
                let (_, name) = BUTTONS.iter().find(|(k, _)| *k == key).ok_or_else(|| Error::Invalid(format!("unknown key {key}")))?;
                self.button(name)
            }
            _ => Err(Error::Unsupported(format!("media.tv.{action}"))),
        }
    }

    fn on_message(&self, _subscription: u32, _data: &[u8]) -> Result<()> {
        // Answers are read during the calls; nothing is subscribed to between them.
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.request("system/getSystemInfo", Value::Null)?;
        let lists = self.lists.borrow();
        Ok(json!({"info": info, "apps": lists.apps.len(), "inputs": lists.inputs.iter().map(|(id, label, _)| json!([id, label])).collect::<Vec<_>>()}))
    }

    fn close(&self) {
        self.drop_link();
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let answer = host::request("GET", &format!("http://{host_}:3000/"), &[], None, 2000).ok()?;
        String::from_utf8_lossy(&answer.body).contains("Hello world").then(|| Found {
            model: "LG webOS TV".into(),
            note: Some("acceptez Breezone sur le téléviseur pour l'ajouter".into()),
            ..Found::default()
        })
    }

    fn probe(host_: &str) -> Option<String> {
        Self::identify(host_, None).map(|f| f.model)
    }

    fn pair(step: &str, input: Value) -> Result<Paired> {
        if step != "link" {
            return Err(Error::Unsupported(format!("unknown step {step}")));
        }
        let host_ = input["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid address".into()))?;
        let (socket, key) = match open_link(host_, None, PROMPT_S) {
            Ok(done) => done,
            Err(Error::Unreachable(m)) if m == "timeout" => {
                return Ok(Paired::Waiting(
                    match input["lang"].as_str() {
                        Some("en") => "Accept Breezone on the TV with its remote when it asks, then click « Add » again.",
                        Some("es") => "Acepte Breezone en el televisor con su mando cuando lo pida y vuelva a hacer clic en «Añadir».",
                        _ => "Acceptez Breezone sur le téléviseur avec sa télécommande quand il le demande, puis cliquez à nouveau sur « Ajouter ».",
                    }
                    .into(),
                ))
            }
            Err(e) => return Err(e),
        };
        let next = Cell::new(0);
        let info = call(socket, &next, "system/getSystemInfo", Value::Null).unwrap_or(Value::Null);
        let sw = call(socket, &next, "com.webos.service.update/getCurrentSWInformation", Value::Null).unwrap_or(Value::Null);
        host::unsubscribe(socket);
        if key.is_empty() {
            return Err(Error::Invalid("the TV gave no key".into()));
        }
        let mut config = json!({"host": host_});
        if let Some(id) = sw["device_id"].as_str() {
            config["device_id"] = json!(id.to_ascii_lowercase());
        }
        let name = info["modelName"].as_str().map(|m| format!("LG {m}")).unwrap_or_else(|| "LG webOS".into());
        Ok(Paired::Done(PairedSource { config: config.to_string(), secret: key, name }))
    }
}

fn tv_device(kept: &Value) -> breezone_module_sdk::DeviceInfo {
    let name = kept["model"].as_str().map(|m| format!("Téléviseur {m}")).unwrap_or_else(|| "Téléviseur LG".into());
    device("tv".to_string(), "media.tv", &["media.tv@1"], name)
}

module!(WebOs);
