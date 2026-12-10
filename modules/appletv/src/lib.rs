//! Apple TV (tvOS 15 and later), on the local network, through its Companion link: what the
//! remote of an iPhone uses (see `companion`). Found as it announces `_companion-link._tcp`;
//! paired once with the 4-digit code it shows (HomeKit's Pair Setup), the keys kept as the
//! source's secret.
//!
//! One device `tv` (`media.tv@1`): whether it is awake, its volume when it drives one (a TV or a
//! receiver over HDMI-CEC, a HomePod), the apps it can open; the keys of the remote (HID
//! commands), switched on and off (wake, sleep), an app opened by its name. What plays is not
//! read: that goes through another protocol (MRP over AirPlay), left for later.
//!
//! The link is kept open between readings; its port may change when the Apple TV restarts: its
//! announces are heard and the new port taken.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Paired, PairedSource, Result, State, Value};
use std::cell::{Cell, RefCell};

pub mod companion;
pub mod opack;
mod srp;
mod tlv;

#[cfg(test)]
mod tests;

use companion::{Conn, Credentials, PairSetup};
use opack::O;

pub const SERVICE: &str = "_companion-link._tcp";
/// The name Breezone is listed by on the Apple TV (Settings › Remotes and Devices).
const SHOWN_AS: &str = "Breezone";
/// How long the list of apps is kept (s).
const APPS_FOR: i64 = 600;
/// rpfl: pairing with a code is offered / pairing is switched off.
const PIN_PAIRING: u64 = 0x4000;
const PAIRING_DISABLED: u64 = 0x04;

/// The keys of `media.tv` and their HID command.
const KEYS: &[(&str, i64)] = &[
    ("up", 1),
    ("down", 2),
    ("left", 3),
    ("right", 4),
    ("back", 5),
    ("menu", 5),
    ("ok", 6),
    ("home", 7),
    ("volume_up", 8),
    ("volume_down", 9),
    ("play_pause", 14),
    ("channel_up", 15),
    ("channel_down", 16),
    ("info", 17),
];
const SLEEP: i64 = 12;
const WAKE: i64 = 13;
/// `_mcc`: the volume asked, or set (0 to 1).
const GET_VOLUME: i64 = 5;
const SET_VOLUME: i64 = 6;

fn say(lang: &str, fr: &str, en: &str, es: &str) -> String {
    match lang {
        "en" => en,
        "es" => es,
        _ => fr,
    }
    .to_string()
}

/// "ip:port" or "name:port" of the local network.
fn valid_host(host_: &str) -> bool {
    !host_.is_empty() && host_.len() <= 253 && host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

pub(crate) fn uuid_v4(mut b: [u8; 16]) -> String {
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex::encode_upper(b);
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// The name of a model (`rpMd` of its announces).
pub fn model_name(raw: &str) -> String {
    match raw {
        "AppleTV5,3" => "Apple TV HD".into(),
        "AppleTV6,2" => "Apple TV 4K".into(),
        "AppleTV11,1" => "Apple TV 4K (2e génération)".into(),
        "AppleTV14,1" => "Apple TV 4K (3e génération)".into(),
        r if r.starts_with("AppleTV") => format!("Apple TV ({r})"),
        r => r.to_string(),
    }
}

/// The 4 digits the Apple TV shows, from what was typed.
fn pin(typed: &str) -> Option<String> {
    let digits: String = typed.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    (digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit())).then_some(digits)
}

/// The awake state of `FetchAttentionState` and of the `SystemStatus` events: asleep (1) or not.
fn awake(state: i64) -> Option<bool> {
    match state {
        1 => Some(false),
        2..=4 => Some(true),
        _ => None,
    }
}

thread_local! {
    /// The pairing started (`start`), kept by Breezone with this instance until `finish`.
    static STARTED: RefCell<Option<PairSetup>> = const { RefCell::new(None) };
}

pub struct AppleTv {
    /// "ip:port" of its Companion service; the port follows its announces.
    addr: RefCell<String>,
    credentials: Credentials,
    model: Option<String>,
    link: RefCell<Option<Conn>>,
    /// Its announces, heard to follow its port.
    announces: Cell<Option<u32>>,
    /// (bundle id, name), and when they were asked.
    apps: RefCell<(i64, Vec<(String, String)>)>,
    /// Awake, as it last said.
    awake: Cell<Option<bool>>,
}

impl AppleTv {
    fn ip(&self) -> String {
        let a = self.addr.borrow();
        a.rsplit_once(':').map_or(a.as_str(), |(h, _)| h).to_string()
    }

    /// The verified link, opened again when it was lost: the session the remote needs started,
    /// the events of its state asked for.
    fn with_link<T>(&self, f: impl FnOnce(&mut Conn) -> Result<T>) -> Result<T> {
        if self.announces.get().is_none() {
            self.announces.set(host::watch_mdns(SERVICE).ok());
        }
        let mut link = self.link.borrow_mut();
        if link.is_none() {
            let mut conn = Conn::verify(&self.addr.borrow(), &self.credentials)?;
            Self::start_session(&mut conn, &self.credentials)?;
            *link = Some(conn);
        }
        let conn = link.as_mut().expect("link");
        let out = f(conn);
        self.handle_events(conn);
        if matches!(out, Err(Error::Unreachable(_))) {
            *link = None;
        }
        out
    }

    fn start_session(conn: &mut Conn, c: &Credentials) -> Result<()> {
        let id = hex::encode(&c.client_id[..c.client_id.len().min(6)]);
        conn.request(
            "_systemInfo",
            O::dict([
                ("_bf", O::Int(0)),
                ("_cf", O::Int(512)),
                ("_clFl", O::Int(128)),
                ("_i", O::Str(id)),
                ("_idsID", O::Str(String::from_utf8_lossy(&c.client_id).into_owned())),
                ("_pubID", O::s("FF:42:72:65:65:7A")),
                ("_sf", O::Int(256)),
                ("_sv", O::s("170.18")),
                ("model", O::s("iPhone10,6")),
                ("name", O::s(SHOWN_AS)),
            ]),
        )?;
        conn.request("_touchStart", O::dict([("_height", O::Float(1000.0)), ("_tFl", O::Int(0)), ("_width", O::Float(1000.0))]))?;
        let local = i64::from(u32::from_be_bytes(companion::random::<4>()));
        conn.request("_sessionStart", O::dict([("_srvT", O::s("com.apple.tvremoteservices")), ("_sid", O::Int(local))]))?;
        // Older tvOS do not know it; newer ones answer nothing about their state without it.
        let _ = conn.request("TVRCSessionStart", O::dict([("ProtocolVersionKey", O::s("1.2"))]));
        conn.event("_interest", O::dict([("_regEvents", O::List(vec![O::s("_iMC"), O::s("SystemStatus"), O::s("TVSystemStatus")]))]))
    }

    fn handle_events(&self, conn: &mut Conn) {
        for (name, content) in conn.events.drain(..) {
            if matches!(name.as_str(), "SystemStatus" | "TVSystemStatus") {
                if let Some(a) = content.get("state").and_then(O::as_i64).and_then(awake) {
                    self.awake.set(Some(a));
                }
            }
        }
    }

    fn drop_link(&self) {
        self.link.borrow_mut().take();
    }

    fn hid(&self, command: i64, press: bool) -> Result<()> {
        self.with_link(|c| {
            if press {
                c.request("_hidC", O::dict([("_hBtS", O::Int(1)), ("_hidC", O::Int(command))]))?;
            }
            c.request("_hidC", O::dict([("_hBtS", O::Int(2)), ("_hidC", O::Int(command))])).map(|_| ())
        })
    }

    /// The apps it can open, asked again after ten minutes.
    fn apps(&self) -> Result<Vec<(String, String)>> {
        let (at, list) = self.apps.borrow().clone();
        if at > 0 && host::now() - at < APPS_FOR {
            return Ok(list);
        }
        let answer = self.with_link(|c| c.request("FetchLaunchableApplicationsEvent", O::dict([])))?;
        let mut list: Vec<(String, String)> = answer.entries().iter().filter_map(|(k, v)| Some((k.as_str()?.to_string(), v.as_str()?.to_string()))).collect();
        list.sort_by_key(|a| a.1.to_lowercase());
        *self.apps.borrow_mut() = (host::now(), list.clone());
        Ok(list)
    }

    fn state(&self) -> Result<State> {
        // The link first: a refusal there (Breezone forgotten) is told; the answers after are
        // only what this Apple TV knows how to answer.
        self.with_link(|_| Ok(()))?;
        let attention = self.with_link(|c| c.request("FetchAttentionState", O::dict([]))).ok();
        if let Some(a) = attention.as_ref().and_then(|a| a.get("state")).and_then(O::as_i64).and_then(awake) {
            self.awake.set(Some(a));
        }
        // Not said: it answers, so it is awake enough to be driven.
        let on = self.awake.get().unwrap_or(true);
        let mut s = State::new();
        s.insert("on".into(), json!(on));
        if let Some(m) = &self.model {
            s.insert("model".into(), json!(m));
        }
        if !on {
            return Ok(s);
        }
        if let Ok(v) = self.with_link(|c| c.request("_mcc", O::dict([("_mcc", O::Int(GET_VOLUME))]))) {
            if let Some(vol) = v.get("_vol").and_then(O::as_f64) {
                s.insert("volume".into(), json!((vol * 100.0).round().clamp(0.0, 100.0) as i64));
            }
        }
        if let Ok(apps) = self.apps() {
            s.insert("apps".into(), json!(apps.iter().map(|(_, n)| n).collect::<Vec<_>>()));
        }
        Ok(s)
    }
}

impl Driver for AppleTv {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let addr = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&addr) || !addr.contains(':') {
            return Err(Error::Invalid("invalid Apple TV address (ip:port)".into()));
        }
        let secret = match secret {
            Some(Value::String(s)) => breezone_module_sdk::serde_json::from_str(&s).unwrap_or(Value::Null),
            Some(v) => v,
            None => Value::Null,
        };
        let credentials = Credentials::from_json(&secret).ok_or_else(|| Error::Invalid("the Apple TV is not paired with Breezone yet: add it again".into()))?;
        let model = config["model"].as_str().filter(|m| !m.is_empty()).map(str::to_string);
        Ok(AppleTv { addr: RefCell::new(addr), credentials, model, link: RefCell::new(None), announces: Cell::new(None), apps: RefCell::new((0, vec![])), awake: Cell::new(None) })
    }

    fn describe(&self) -> Result<Described> {
        let name = self.model.clone().unwrap_or_else(|| "Apple TV".into());
        Ok(Described { model: name.clone(), firmware: None, devices: vec![device("tv", "media.tv", &["media.tv@1"], name)], identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        // Unreachable: asleep deep enough to drop its link, or away; shown off rather than as an
        // error when it was seen before.
        match self.state() {
            Ok(s) => Ok(vec![("tv".into(), s)]),
            Err(Error::Invalid(m)) => Err(Error::Invalid(m)),
            Err(e) => {
                self.drop_link();
                if self.awake.get().is_none() {
                    return Err(e);
                }
                Ok(vec![("tv".into(), State::from_iter([("on".to_string(), json!(false))]))])
            }
        }
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if reference != "tv" || trait_name != "media.tv" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        match action {
            "set" => {
                if let Some(on) = params.get("on").and_then(Value::as_bool) {
                    self.hid(if on { WAKE } else { SLEEP }, false)?;
                    self.awake.set(Some(on));
                }
                if let Some(v) = params.get("volume").and_then(Value::as_i64) {
                    let vol = v.clamp(0, 100) as f64 / 100.0;
                    self.with_link(|c| c.request("_mcc", O::dict([("_mcc", O::Int(SET_VOLUME)), ("_vol", O::Float(vol))]))).map_err(|e| match e {
                        Error::Invalid(_) => Error::Unsupported("the Apple TV drives no volume here (no TV or receiver over HDMI-CEC)".into()),
                        e => e,
                    })?;
                }
                if params.get("muted").is_some() && params.len() == 1 {
                    return Err(Error::Unsupported("the Apple TV has no mute".into()));
                }
                Ok(())
            }
            "launch_app" => {
                let wanted = params.get("app").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`app` is required".into()))?;
                let apps = self.apps()?;
                let id = apps.iter().find(|(id, name)| name == wanted || id == wanted).map(|(id, _)| id.clone()).ok_or_else(|| Error::Invalid(format!("unknown app {wanted}")))?;
                self.with_link(|c| c.request("_launchApp", O::dict([("_bundleID", O::Str(id))]))).map(|_| ())
            }
            "key" => {
                let key = params.get("key").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`key` is required".into()))?;
                let (_, command) = KEYS.iter().find(|(k, _)| *k == key).ok_or_else(|| Error::Unsupported(format!("the Apple TV has no key {key}")))?;
                self.hid(*command, true)
            }
            _ => Err(Error::Unsupported(format!("media.tv.{action}"))),
        }
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if Some(subscription) == self.announces.get() {
            // Its new port, when it restarted.
            if let Some(a) = host::announced(data) {
                if a.ip.to_string() == self.ip() && a.port > 0 && a.txt.get("rpmd").is_some_and(|m| m.starts_with("AppleTV")) {
                    let addr = format!("{}:{}", a.ip, a.port);
                    if *self.addr.borrow() != addr {
                        *self.addr.borrow_mut() = addr;
                        self.drop_link();
                    }
                }
            }
            return Ok(());
        }
        let mut link = self.link.borrow_mut();
        if let Some(conn) = link.as_mut().filter(|c| c.subscription == subscription) {
            conn.received(data);
            if conn.drain().is_err() {
                *link = None;
                return Ok(());
            }
            self.handle_events(conn);
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let attention = self.with_link(|c| c.request("FetchAttentionState", O::dict([]))).map(|a| format!("{a:?}"));
        Ok(json!({
            "address": *self.addr.borrow(),
            "model": self.model,
            "attention": attention.unwrap_or_else(|e| format!("{e:?}")),
            "apps": self.apps.borrow().1.len(),
        }))
    }

    fn close(&self) {
        self.drop_link();
        if let Some(s) = self.announces.take() {
            host::unsubscribe(s);
        }
    }

    /// An Apple TV, as it announces its Companion service.
    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let a = announced?;
        let txt = |k: &str| a["txt"][k].as_str().map(|v| v.trim_end_matches('\0').trim().to_string()).filter(|v| !v.is_empty());
        let raw = txt("rpmd")?;
        if !raw.starts_with("AppleTV") {
            return None;
        }
        let port = a["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0)?;
        let name = a["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Apple TV").to_string();
        let flags = txt("rpfl").and_then(|f| u64::from_str_radix(f.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
        let (note, unsupported) = if flags & PAIRING_DISABLED != 0 {
            (format!("« {name} » · l'accès est limité : dans ses Réglages (AirPlay et HomeKit), autorisez l'accès à tout le monde sur le réseau"), true)
        } else if flags & PIN_PAIRING == 0 && flags != 0 {
            (format!("« {name} » · cette Apple TV ne propose pas d'appairage par code (tvOS 15 ou plus récent requis)"), true)
        } else {
            (format!("« {name} » · saisissez le code affiché par l'Apple TV pour l'ajouter"), false)
        };
        Some(Found { model: model_name(&raw), note: Some(note), unsupported, port: Some(port), host: Some(format!("{host_}:{port}")), ..Found::default() })
    }

    /// `start` (the Apple TV shows a code), then `finish` with that code, or `cancel`.
    fn pair(step: &str, input: Value) -> Result<Paired> {
        let lang = input["lang"].as_str().unwrap_or("fr").to_string();
        let addr = input["host"].as_str().map(str::trim).filter(|h| valid_host(h) && h.contains(':')).ok_or_else(|| Error::Invalid("invalid address".into()))?.to_string();
        let unreachable = |e: Error| match e {
            Error::Unreachable(_) => Error::Unreachable(say(
                &lang,
                "L'Apple TV ne répond pas : vérifiez qu'elle est allumée et sur le même réseau.",
                "The Apple TV does not answer: check it is on and on the same network.",
                "El Apple TV no responde: compruebe que está encendido y en la misma red.",
            )),
            e => e,
        };
        match step {
            "start" => {
                // A pairing left half-done keeps the Apple TV busy: the previous one is dropped first.
                STARTED.with(|s| s.borrow_mut().take());
                let p = PairSetup::start(&addr).map_err(unreachable)?;
                STARTED.with(|s| *s.borrow_mut() = Some(p));
                Ok(Paired::Next)
            }
            "cancel" => {
                STARTED.with(|s| s.borrow_mut().take());
                Ok(Paired::Next)
            }
            "finish" => {
                let code = pin(input["code"].as_str().unwrap_or_default()).ok_or_else(|| {
                    Error::Invalid(say(&lang, "Le code de l'Apple TV a 4 chiffres.", "The Apple TV's code has 4 digits.", "El código del Apple TV tiene 4 cifras."))
                })?;
                let started = STARTED.with(|s| s.borrow_mut().take()).filter(|p| p.addr == addr).ok_or_else(|| {
                    Error::Invalid(say(
                        &lang,
                        "L'appairage n'est plus en cours : recommencez.",
                        "The pairing is no longer under way: start again.",
                        "El emparejamiento ya no está en curso: vuelva a empezar.",
                    ))
                })?;
                let credentials = started.finish(&code, SHOWN_AS).map_err(|e| match e {
                    Error::Invalid(m) if m == "CODE" => Error::Invalid(say(
                        &lang,
                        "Ce n'est pas le code affiché par l'Apple TV : saisissez le nouveau code qu'elle affiche.",
                        "This is not the code the Apple TV showed: type the new code it shows.",
                        "No es el código que mostraba el Apple TV: escriba el nuevo código que muestra.",
                    )),
                    e => unreachable(e),
                })?;
                let model = input["model"].as_str().filter(|m| !m.is_empty()).unwrap_or("Apple TV");
                Ok(Paired::Done(PairedSource { config: json!({"host": addr, "model": model}).to_string(), secret: credentials.to_json().to_string(), name: model.to_string() }))
            }
            other => Err(Error::Unsupported(format!("unknown step {other}"))),
        }
    }
}

module!(AppleTv);
