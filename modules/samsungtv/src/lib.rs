//! Samsung TVs with Tizen (2016 and later), on the local network.
//!
//! - The remote: a WebSocket `wss://tv:8002/api/v2/channels/samsung.remote.control`. The TV asks
//!   once on its screen whether it lets Breezone in (`pairing: button`), then gives a token, kept
//!   as the source's secret, with which it no longer asks. Keys, the list of apps.
//! - The REST API on port 8001: what the TV is, which app runs, launching an app.
//! - Volume and mute: UPnP `RenderingControl` on port 9197. It is also what tells the power: in
//!   standby the TV keeps its REST API (and sometimes the remote) but no longer answers UPnP, and
//!   models before 2019 do not say their `PowerState`.
//!
//! A TV in standby is turned on by Wake-on-LAN, to its MAC address (its setting « Power on with
//! mobile » must be on).

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Paired, PairedSource, Result, State, Value};
use std::cell::{Cell, RefCell};

#[cfg(test)]
mod tests;

/// « Breezone », in base64: the name the TV shows in its prompt and its list of devices.
const NAME_B64: &str = "QnJlZXpvbmU%3D";
const ANSWER_MS: u32 = 5000;
/// How long the user has to accept Breezone on the TV.
const PROMPT_S: i64 = 30;
/// How long the list of apps is kept (s).
const LISTS_FOR: i64 = 600;
/// How many apps are asked whether they run, per reading (the REST API asks one by one).
const APPS_PER_READ: usize = 3;
/// After a change of volume, how many times (and how often, ms) it is read back until the TV
/// shows it.
/// How long the TV is taken as off once Breezone turned it off (s).
const OFF_FOR: i64 = 15;
const SETTLE_TRIES: u32 = 6;
const SETTLE_MS: u32 = 250;
const RENDERING: &str = "urn:schemas-upnp-org:service:RenderingControl:1";

/// The keys of `media.tv`, with their Samsung name (`play_pause` alternates play and pause).
const BUTTONS: &[(&str, &str)] = &[
    ("up", "KEY_UP"),
    ("down", "KEY_DOWN"),
    ("left", "KEY_LEFT"),
    ("right", "KEY_RIGHT"),
    ("ok", "KEY_ENTER"),
    ("back", "KEY_RETURN"),
    ("home", "KEY_HOME"),
    ("menu", "KEY_MENU"),
    ("volume_up", "KEY_VOLUP"),
    ("volume_down", "KEY_VOLDOWN"),
    ("channel_up", "KEY_CHUP"),
    ("channel_down", "KEY_CHDOWN"),
    ("mute", "KEY_MUTE"),
    ("info", "KEY_INFO"),
];

/// The inputs, chosen by their key (the TV does not say which one is shown).
const INPUTS: &[(&str, &str)] = &[("TV", "KEY_TV"), ("HDMI 1", "KEY_HDMI1"), ("HDMI 2", "KEY_HDMI2"), ("HDMI 3", "KEY_HDMI3"), ("HDMI 4", "KEY_HDMI4")];

fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

fn remote_url(host_: &str, token: Option<&str>) -> String {
    let mut url = format!("wss://{host_}:8002/api/v2/channels/samsung.remote.control?name={NAME_B64}");
    if let Some(t) = token.filter(|t| t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
        url.push_str(&format!("&token={t}"));
    }
    url
}

/// Opens the remote's socket and waits for the TV to let Breezone in: the socket and the token
/// it gives (the one given when it gives none).
fn open_remote(host_: &str, token: Option<&str>, wait_s: i64) -> Result<(u32, String)> {
    let socket = host::subscribe(&remote_url(host_, token))?;
    let until = host::now() + wait_s.max(1);
    loop {
        let left = ((until - host::now()).max(1) as u32 * 1000).min(30_000);
        let raw = match host::receive(socket, left) {
            Ok(r) => r,
            Err(e) => {
                host::unsubscribe(socket);
                return Err(e);
            }
        };
        let Ok(m) = breezone_module_sdk::serde_json::from_slice::<Value>(&raw) else { continue };
        match m["event"].as_str() {
            Some("ms.channel.connect") => {
                let given = m["data"]["token"].as_str().map(str::to_string).or(token.map(str::to_string)).unwrap_or_else(|| "accepted".into());
                return Ok((socket, given));
            }
            Some("ms.channel.unauthorized") => {
                host::unsubscribe(socket);
                return Err(Error::Invalid("the TV refused Breezone: allow it in Settings › General › External Device Manager › Device Connection Manager".into()));
            }
            Some("ms.channel.timeOut") => {
                host::unsubscribe(socket);
                return Err(Error::Unreachable("timeout".into()));
            }
            _ => {}
        }
        if host::now() >= until {
            host::unsubscribe(socket);
            return Err(Error::Unreachable("timeout".into()));
        }
    }
}

fn key_message(key: &str) -> String {
    json!({"method": "ms.remote.control", "params": {"Cmd": "Click", "DataOfCmd": key, "Option": "false", "TypeOfRemote": "SendRemoteKey"}}).to_string()
}

/// The text between `<tag>` and `</tag>`.
fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let end = xml[start..].find(&format!("</{name}>"))? + start;
    Some(xml[start..end].trim())
}

/// The installed apps: (id, name).
#[derive(Default)]
struct Apps {
    list: Vec<(String, String)>,
    at: i64,
    /// Where the round of « does it run » goes on, and the app last seen running.
    next: usize,
    running: Option<String>,
}

pub struct SamsungTv {
    host: String,
    token: String,
    device_id: Option<String>,
    remote: RefCell<Option<u32>>,
    apps: RefCell<Apps>,
    paused: Cell<bool>,
    /// Until when (unix s) the TV is taken as off after Breezone turned it off: it still answers a
    /// few seconds, and a key sent then would turn it on again.
    off_until: Cell<i64>,
}

impl SamsungTv {
    fn rest(&self, method: &str, path: &str) -> Result<Value> {
        let answer = host::request(method, &format!("http://{}:8001/api/v2/{path}", self.host), &[], None, 3000)?;
        if answer.status >= 400 {
            return Err(Error::Invalid(format!("{path}: {}", answer.status)));
        }
        Ok(breezone_module_sdk::serde_json::from_slice(&answer.body).unwrap_or(Value::Null))
    }

    /// One action of `RenderingControl`; its answer as text.
    fn upnp(&self, action: &str, args: &str) -> Result<String> {
        let body = format!(
            "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{RENDERING}\"><InstanceID>0</InstanceID><Channel>Master</Channel>{args}</u:{action}></s:Body></s:Envelope>"
        );
        let soap = format!("\"{RENDERING}#{action}\"");
        let headers = [("Content-Type", "text/xml; charset=\"utf-8\""), ("SOAPAction", soap.as_str())];
        let answer = host::request("POST", &format!("http://{}:9197/upnp/control/RenderingControl1", self.host), &headers, Some(body.as_bytes()), 2000)?;
        if answer.status >= 400 {
            return Err(Error::Invalid(format!("{action}: {}", answer.status)));
        }
        Ok(String::from_utf8_lossy(&answer.body).into_owned())
    }

    /// The remote's socket, opened again when it was lost.
    fn remote(&self) -> Result<u32> {
        if let Some(s) = *self.remote.borrow() {
            return Ok(s);
        }
        let (socket, _) = open_remote(&self.host, Some(&self.token), 6).map_err(|e| match e {
            Error::Unreachable(m) if m == "timeout" => Error::Invalid("the TV no longer knows Breezone: remove the source and add it again".into()),
            e => e,
        })?;
        *self.remote.borrow_mut() = Some(socket);
        Ok(socket)
    }

    fn drop_remote(&self) {
        if let Some(s) = self.remote.borrow_mut().take() {
            host::unsubscribe(s);
        }
    }

    /// Sends on the remote's socket, once more on a new socket when it was closed.
    fn send(&self, message: &str) -> Result<()> {
        let socket = self.remote()?;
        if host::send(socket, message.as_bytes()).is_ok() {
            return Ok(());
        }
        self.drop_remote();
        host::send(self.remote()?, message.as_bytes())
    }

    fn key(&self, key: &str) -> Result<()> {
        if host::now() < self.off_until.get() && key != "KEY_POWER" {
            return Err(Error::Invalid("the TV is turning off".into()));
        }
        self.send(&key_message(key))
    }

    /// The installed apps, asked again after ten minutes (on the remote's socket).
    fn refresh_apps(&self) -> Result<()> {
        if self.apps.borrow().at > 0 && self.apps.borrow().at + LISTS_FOR > host::now() {
            return Ok(());
        }
        self.send(&json!({"method": "ms.channel.emit", "params": {"event": "ed.installedApp.get", "to": "host"}}).to_string())?;
        let socket = self.remote()?;
        let list = loop {
            let raw = host::receive(socket, ANSWER_MS)?;
            let Ok(m) = breezone_module_sdk::serde_json::from_slice::<Value>(&raw) else { continue };
            if m["event"] == "ed.installedApp.get" {
                break m["data"]["data"].as_array().cloned().unwrap_or_default();
            }
        };
        let mut apps = self.apps.borrow_mut();
        apps.list = list.iter().filter_map(|a| Some((a["appId"].as_str()?.to_string(), a["name"].as_str()?.to_string()))).collect();
        apps.at = host::now();
        apps.next = 0;
        Ok(())
    }

    /// The app on the screen: the one last seen first, then a few more of the list in turn.
    fn running_app(&self) -> Option<String> {
        let (last, ids) = {
            let apps = self.apps.borrow();
            if apps.list.is_empty() {
                return None;
            }
            let n = apps.list.len();
            let ids: Vec<String> = (0..APPS_PER_READ.min(n)).map(|i| apps.list[(apps.next + i) % n].0.clone()).collect();
            (apps.running.clone(), ids)
        };
        let runs = |id: &str| self.rest("GET", &format!("applications/{id}")).is_ok_and(|a| a["running"] == true && a["visible"] != false);
        if let Some(id) = last.filter(|id| runs(id)) {
            return Some(id);
        }
        let found = ids.iter().find(|id| runs(id)).cloned();
        let mut apps = self.apps.borrow_mut();
        let n = apps.list.len();
        apps.next = (apps.next + APPS_PER_READ) % n;
        apps.running = found.clone();
        found
    }

    fn state(&self) -> State {
        let mut s = State::new();
        if host::now() < self.off_until.get() {
            s.insert("on".into(), json!(false));
            return s;
        }
        // UPnP is off in standby, the REST API is not; asked twice, not to take a lost answer for
        // a standby.
        let volume = || self.upnp("GetVolume", "").ok().and_then(|x| tag(&x, "CurrentVolume").and_then(|v| v.parse::<i64>().ok()));
        let Some(volume) = volume().or_else(volume) else {
            s.insert("on".into(), json!(false));
            self.drop_remote();
            return s;
        };
        s.insert("on".into(), json!(true));
        s.insert("volume".into(), json!(volume.clamp(0, 100)));
        if let Some(m) = self.upnp("GetMute", "").ok().and_then(|x| tag(&x, "CurrentMute").map(|m| m == "1")) {
            s.insert("muted".into(), json!(m));
        }
        s.insert("inputs".into(), json!(INPUTS.iter().map(|(l, _)| l).collect::<Vec<_>>()));
        if self.refresh_apps().is_ok() {
            if let Some(id) = self.running_app() {
                if let Some((_, name)) = self.apps.borrow().list.iter().find(|(i, _)| *i == id) {
                    s.insert("app".into(), json!(name));
                }
            }
            s.insert("apps".into(), json!(self.apps.borrow().list.iter().map(|(_, n)| n).collect::<Vec<_>>()));
        }
        s
    }
}

impl Driver for SamsungTv {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid TV address".into()));
        }
        // A key of digits only comes as a JSON number.
        let token = match secret {
            Some(Value::String(s)) => s,
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        if token.is_empty() {
            return Err(Error::Invalid("the TV has not let Breezone in yet: add it again".into()));
        }
        let device_id = config["device_id"].as_str().filter(|d| !d.is_empty()).map(str::to_string);
        Ok(SamsungTv { host: host_, token, device_id, remote: RefCell::new(None), apps: RefCell::new(Apps::default()), paused: Cell::new(false), off_until: Cell::new(0) })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.rest("GET", "")?;
        let d = &info["device"];
        let id = d["wifiMac"].as_str().filter(|m| !m.is_empty()).map(str::to_ascii_lowercase);
        if let (Some(expected), Some(id)) = (&self.device_id, &id) {
            if expected != id {
                return Err(Error::Invalid(format!("another TV answers at this address ({id}): scan the network again")));
            }
        }
        let model = d["modelName"].as_str().unwrap_or("Smart TV");
        let name = d["name"].as_str().map(|n| n.trim_start_matches("[TV]").trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Samsung {model}"));
        Ok(Described {
            model: format!("Samsung {model}"),
            firmware: d["firmwareVersion"].as_str().filter(|f| !f.is_empty() && *f != "Unknown").map(str::to_string),
            devices: vec![device("tv".to_string(), "media.tv", &["media.tv@1"], format!("Téléviseur {name}"))],
            identity: id,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(vec![("tv".into(), self.state())])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if reference != "tv" || trait_name != "media.tv" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        match action {
            "set" => {
                if let Some(on) = params.get("on").and_then(Value::as_bool) {
                    let is_on = host::now() >= self.off_until.get() && self.upnp("GetVolume", "").is_ok();
                    if on && !is_on {
                        // In standby the remote no longer answers: the TV wakes on its MAC
                        // address (« Power on with mobile » in its network settings).
                        let mac = self.device_id.as_deref().ok_or_else(|| Error::Unsupported("the MAC address of the TV is unknown: add it again".into()))?;
                        host::wake_on_lan(mac, Some(&self.host))?;
                        self.off_until.set(0);
                        return Ok(());
                    }
                    if !on && is_on {
                        // KEY_POWER toggles, on a socket opened for it (one the TV closed would
                        // lose it).
                        self.drop_remote();
                        self.key("KEY_POWER")?;
                        self.drop_remote();
                        self.off_until.set(host::now() + OFF_FOR);
                        return Ok(());
                    }
                    if !on {
                        return Ok(());
                    }
                }
                if let Some(v) = params.get("volume").and_then(Value::as_i64) {
                    let v = v.clamp(0, 100);
                    self.upnp("SetVolume", &format!("<DesiredVolume>{v}</DesiredVolume>"))?;
                    // The TV takes a moment to apply it: the reading that follows the action
                    // would show the former volume.
                    for _ in 0..SETTLE_TRIES {
                        if self.upnp("GetVolume", "").ok().and_then(|x| tag(&x, "CurrentVolume").and_then(|c| c.parse::<i64>().ok())) == Some(v) {
                            break;
                        }
                        host::wait(SETTLE_MS);
                    }
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    self.upnp("SetMute", &format!("<DesiredMute>{}</DesiredMute>", u8::from(m)))?;
                }
                Ok(())
            }
            "select_input" => {
                let wanted = params.get("input").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`input` is required".into()))?;
                let (_, key) = INPUTS.iter().find(|(l, _)| *l == wanted).ok_or_else(|| Error::Invalid(format!("unknown input {wanted}")))?;
                self.key(key)
            }
            "launch_app" => {
                let wanted = params.get("app").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`app` is required".into()))?;
                self.refresh_apps()?;
                let id = self.apps.borrow().list.iter().find(|(id, name)| name == wanted || id == wanted).map(|(id, _)| id.clone());
                let id = id.ok_or_else(|| Error::Invalid(format!("unknown app {wanted}")))?;
                if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_') {
                    return Err(Error::Invalid("invalid app".into()));
                }
                self.rest("POST", &format!("applications/{id}"))?;
                self.apps.borrow_mut().running = Some(id);
                Ok(())
            }
            "key" => {
                let key = params.get("key").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`key` is required".into()))?;
                if key == "play_pause" {
                    let pause = !self.paused.get();
                    self.key(if pause { "KEY_PAUSE" } else { "KEY_PLAY" })?;
                    self.paused.set(pause);
                    return Ok(());
                }
                let (_, name) = BUTTONS.iter().find(|(k, _)| *k == key).ok_or_else(|| Error::Invalid(format!("unknown key {key}")))?;
                self.key(name)
            }
            _ => Err(Error::Unsupported(format!("media.tv.{action}"))),
        }
    }

    fn on_message(&self, _subscription: u32, _data: &[u8]) -> Result<()> {
        // What the TV tells between calls (other remotes connecting…) is of no use here.
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.rest("GET", "")?;
        let apps = self.apps.borrow();
        Ok(json!({"device": info["device"], "upnp": self.upnp("GetVolume", "").is_ok(), "apps": apps.list.len(), "running": apps.running}))
    }

    fn close(&self) {
        self.drop_remote();
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let answer = host::request("GET", &format!("http://{host_}:8001/api/v2/"), &[], None, 2000).ok()?;
        let info: Value = breezone_module_sdk::serde_json::from_slice(&answer.body).ok()?;
        let d = &info["device"];
        if d["type"] != "Samsung SmartTV" {
            return None;
        }
        let mac = d["wifiMac"].as_str().map(str::to_ascii_lowercase);
        Some(Found {
            model: format!("Samsung {}", d["modelName"].as_str().unwrap_or("Smart TV")),
            note: Some("acceptez Breezone sur le téléviseur pour l'ajouter".into()),
            device_id: mac.clone(),
            mac,
            // Before 2016 (Orsay) the TV has no such remote socket.
            unsupported: d["OS"].as_str().is_some_and(|os| os != "Tizen"),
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
        let (socket, token) = match open_remote(host_, None, PROMPT_S) {
            Ok(done) => done,
            Err(Error::Unreachable(m)) if m == "timeout" => {
                return Ok(Paired::Waiting(
                    match input["lang"].as_str() {
                        Some("en") => "Allow Breezone on the TV with its remote when it asks, then click « Add » again.",
                        Some("es") => "Permita Breezone en el televisor con su mando cuando lo pida y vuelva a hacer clic en «Añadir».",
                        _ => "Autorisez Breezone sur le téléviseur avec sa télécommande quand il le demande, puis cliquez à nouveau sur « Ajouter ».",
                    }
                    .into(),
                ))
            }
            Err(e) => return Err(e),
        };
        host::unsubscribe(socket);
        let info = host::request("GET", &format!("http://{host_}:8001/api/v2/"), &[], None, 3000)
            .ok()
            .and_then(|a| breezone_module_sdk::serde_json::from_slice::<Value>(&a.body).ok())
            .unwrap_or(Value::Null);
        let d = &info["device"];
        let mut config = json!({"host": host_});
        if let Some(mac) = d["wifiMac"].as_str().filter(|m| !m.is_empty()) {
            config["device_id"] = json!(mac.to_ascii_lowercase());
        }
        let name = d["modelName"].as_str().map(|m| format!("Samsung {m}")).unwrap_or_else(|| "Samsung TV".into());
        Ok(Paired::Done(PairedSource { config: config.to_string(), secret: token, name }))
    }
}

module!(SamsungTv);
