//! Android TV and Google TV (TCL, Sony, Philips, Hisense, Xiaomi, Chromecast with Google TV,
//! Nvidia Shield…), on the local network, by the protocol of the Google TV app (« Android TV
//! Remote Service », version 2).
//!
//! - The TV knows its clients by their certificate: Breezone makes one of its own
//!   (`host::tls_identity`), kept as the source's secret, and pairs it once on port 6467 with the
//!   code of 6 hexadecimal characters the TV shows (`pairing: code`).
//! - The remote, on port 6466 (TLS with that certificate): messages framed by their length (a
//!   varint). The TV says first what it is and what it can do, then its power, its volume and the
//!   app on its screen as they change, and pings every 5 seconds; Breezone answers each ping and
//!   sends keys and links of apps.
//!
//! A TV in deep standby closes the remote: it is turned on again only when its maker keeps the
//! service running (TCL: « Screenless service »).

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Paired, PairedSource, Result, State, Value};
use sha2::{Digest, Sha256};
use std::cell::RefCell;

mod proto;
#[cfg(test)]
mod tests;

use proto::Msg;

const PAIRING_PORT: u16 = 6467;
const REMOTE_PORT: u16 = 6466;
const ANSWER_MS: u32 = 5000;
/// The TV pings every 5 seconds: silent longer, the remote is taken as lost.
const SILENT_S: i64 = 20;
/// The name the TV shows in its list of remotes.
const CLIENT_NAME: &str = "Breezone";

/// What the remote may do (`code1` of `remote_configure`): pings, keys, the app on the screen,
/// power, volume, links of apps.
const PING: u64 = 1;
const KEY: u64 = 2;
const IME: u64 = 4;
const POWER: u64 = 32;
const VOLUME: u64 = 64;
const APP_LINK: u64 = 512;
const FEATURES: u64 = PING | KEY | IME | POWER | VOLUME | APP_LINK;

/// Key codes of Android (`KEYCODE_…`).
const KEY_POWER: u64 = 26;
const KEY_VOLUME_UP: u64 = 24;
const KEY_VOLUME_DOWN: u64 = 25;
const KEY_MUTE: u64 = 164;
/// A short press (`RemoteDirection.SHORT`).
const SHORT: u64 = 3;

/// The keys of `media.tv`, with their Android code.
const BUTTONS: &[(&str, u64)] = &[
    ("up", 19),
    ("down", 20),
    ("left", 21),
    ("right", 22),
    ("ok", 23),
    ("back", 4),
    ("home", 3),
    ("menu", 82),
    ("play_pause", 85),
    ("volume_up", KEY_VOLUME_UP),
    ("volume_down", KEY_VOLUME_DOWN),
    ("channel_up", 166),
    ("channel_down", 167),
    ("mute", KEY_MUTE),
    ("info", 165),
];

/// The apps offered: (name, link that opens it, its package, as the TV tells the app on screen).
/// A link opens an app more surely than its package.
const APPS: &[(&str, &str, &str)] = &[
    ("YouTube", "https://www.youtube.com", "com.google.android.youtube.tv"),
    ("Netflix", "netflix://", "com.netflix.ninja"),
    ("Prime Video", "https://app.primevideo.com", "com.amazon.amazonvideo.livingroom"),
    ("Disney+", "https://www.disneyplus.com", "com.disney.disneyplus"),
    ("Spotify", "spotify://", "com.spotify.tv.android"),
    ("Plex", "plex://", "com.plexapp.android"),
    ("Twitch", "twitch://home", "tv.twitch.android.app"),
];

fn say(lang: &str, fr: &str, en: &str, es: &str) -> String {
    match lang {
        "en" => en,
        "es" => es,
        _ => fr,
    }
    .to_string()
}

fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

/// The 6 characters of the code the TV shows, in upper case; `None` when it is not one.
fn pairing_code(typed: &str) -> Option<String> {
    let code: String = typed.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_ascii_uppercase();
    (code.len() == 6 && code.chars().all(|c| c.is_ascii_hexdigit())).then_some(code)
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect()
}

/// An RSA public key: (modulus, exponent), big-endian.
type RsaKey = (Vec<u8>, Vec<u8>);

/// The secret that proves the code: SHA-256 of both public keys (modulus then exponent, the
/// client's first) and of the code's last 4 characters; its first byte must be the code's first
/// 2 (else the code was mistyped).
fn pairing_secret(client: &RsaKey, server: &RsaKey, code: &str) -> Option<Vec<u8>> {
    let mut h = Sha256::new();
    for part in [&client.0, &client.1, &server.0, &server.1] {
        h.update(part);
    }
    h.update(unhex(&code[2..]));
    let secret = h.finalize().to_vec();
    (secret[0] == *unhex(&code[..2]).first()?).then_some(secret)
}

/// A message of the pairing: version 2, all well (200), and its own field.
fn outer(field: u32, body: Msg) -> Vec<u8> {
    Msg::new().int(1, 2).int(2, 200).msg(field, body).framed()
}

/// An encoding of the code: hexadecimal, 6 characters.
fn encoding() -> Msg {
    Msg::new().int(1, 3).int(2, 6)
}

/// The next whole message of a subscription, waited for during a call.
fn next_frame(sub: u32, buf: &mut Vec<u8>, until: i64) -> Result<Vec<u8>> {
    loop {
        match proto::take_frame(buf) {
            Ok(Some(frame)) => return Ok(frame),
            Ok(None) => {}
            Err(()) => return Err(Error::Unreachable("the TV sent something unreadable".into())),
        }
        let left = ((until - host::now()).max(1) as u32 * 1000).min(30_000);
        buf.extend(host::receive(sub, left)?);
        if host::now() > until {
            return Err(Error::Unreachable("timeout".into()));
        }
    }
}

/// A pairing started: the TV shows its code and waits for the secret on this connection.
struct Pairing {
    host: String,
    sub: u32,
    buf: Vec<u8>,
    certificate: String,
    key: String,
}

impl Drop for Pairing {
    fn drop(&mut self) {
        host::unsubscribe(self.sub);
    }
}

thread_local! {
    static STARTED: RefCell<Option<Pairing>> = const { RefCell::new(None) };
}

impl Pairing {
    /// Waits for the message of the pairing that has `field`; any status but 200 ends it.
    fn expect(&mut self, field: u32, lang: &str) -> Result<()> {
        let until = host::now() + i64::from(ANSWER_MS / 1000) * 2;
        loop {
            let frame = next_frame(self.sub, &mut self.buf, until)?;
            let Some(f) = proto::fields(&frame) else { continue };
            match proto::int(&f, 2) {
                Some(200) => {}
                Some(402) => {
                    return Err(Error::Invalid(say(lang, "Le téléviseur refuse ce code.", "The TV refuses this code.", "El televisor rechaza este código.")));
                }
                status => return Err(Error::Invalid(format!("the TV ended the pairing ({})", status.unwrap_or(0)))),
            }
            if proto::get(&f, field).is_some() {
                return Ok(());
            }
        }
    }

    /// Opens the pairing and asks the TV to show its code.
    fn start(host_: &str, lang: &str) -> Result<Pairing> {
        let (certificate, key) = host::tls_identity(CLIENT_NAME)?;
        let sub = host::subscribe_tls(&format!("tls://{host_}:{PAIRING_PORT}"), &certificate, &key)?;
        let mut p = Pairing { host: host_.to_string(), sub, buf: vec![], certificate, key };
        host::send(sub, &outer(10, Msg::new().str(1, "atvremote").str(2, CLIENT_NAME)))?;
        p.expect(11, lang)?;
        // The code is typed here (role « input »), in hexadecimal.
        host::send(sub, &outer(20, Msg::new().msg(1, encoding()).int(3, 1)))?;
        p.expect(20, lang)?;
        host::send(sub, &outer(30, Msg::new().msg(1, encoding()).int(2, 1)))?;
        p.expect(31, lang)?;
        Ok(p)
    }

    /// The secret of this code; `None` when the code is not the one the TV shows (its check byte).
    fn secret(&self, code: &str) -> Result<Option<Vec<u8>>> {
        let client = host::rsa_key(&self.certificate)?;
        let server = host::peer_rsa_key(self.sub)?;
        Ok(pairing_secret(&client, &server, code))
    }

    fn finish(&mut self, secret: &[u8], lang: &str) -> Result<()> {
        host::send(self.sub, &outer(40, Msg::new().bytes(1, secret)))?;
        self.expect(41, lang)
    }
}

/// What the TV told of itself.
#[derive(Default, Debug)]
struct Seen {
    /// The remote is ready (`remote_set_active` answered).
    active: bool,
    on: Option<bool>,
    /// (level, max)
    volume: Option<(u64, u64)>,
    muted: Option<bool>,
    package: Option<String>,
    vendor: Option<String>,
    model: Option<String>,
    /// When the TV last said something (unix s).
    heard: i64,
}

struct Remote {
    sub: u32,
    buf: Vec<u8>,
}

pub struct AndroidTv {
    host: String,
    device_id: Option<String>,
    certificate: String,
    key: String,
    remote: RefCell<Option<Remote>>,
    seen: RefCell<Seen>,
}

impl AndroidTv {
    fn drop_remote(&self) {
        if let Some(r) = self.remote.borrow_mut().take() {
            host::unsubscribe(r.sub);
        }
        self.seen.borrow_mut().active = false;
    }

    /// What arrived on the remote: each whole message handled, the TV answered.
    fn feed(&self, data: &[u8]) -> Result<()> {
        let (sub, frames) = {
            let mut remote = self.remote.borrow_mut();
            let Some(r) = remote.as_mut() else { return Ok(()) };
            r.buf.extend_from_slice(data);
            let mut frames = vec![];
            loop {
                match proto::take_frame(&mut r.buf) {
                    Ok(Some(f)) => frames.push(f),
                    Ok(None) => break,
                    Err(()) => {
                        drop(remote);
                        self.drop_remote();
                        return Err(Error::Unreachable("the TV sent something unreadable".into()));
                    }
                }
            }
            (r.sub, frames)
        };
        for frame in frames {
            if let Some(answer) = self.handle(&frame) {
                host::send(sub, &answer.framed())?;
            }
        }
        Ok(())
    }

    /// One message of the TV, and what to answer it.
    fn handle(&self, frame: &[u8]) -> Option<Msg> {
        let f = proto::fields(frame)?;
        let mut seen = self.seen.borrow_mut();
        seen.heard = host::now();
        if let Some(configure) = proto::sub(&f, 1) {
            let theirs = proto::int(&configure, 1).unwrap_or(FEATURES);
            if let Some(info) = proto::sub(&configure, 2) {
                seen.model = proto::text(&info, 1).filter(|m| !m.is_empty());
                seen.vendor = proto::text(&info, 2).filter(|v| !v.is_empty());
            }
            let info = Msg::new().str(1, CLIENT_NAME).str(2, CLIENT_NAME).int(3, 1).str(4, "1").str(5, "atvremote").str(6, "1.0.0");
            return Some(Msg::new().msg(1, Msg::new().int(1, FEATURES & theirs).msg(2, info)));
        }
        if proto::get(&f, 2).is_some() {
            seen.active = true;
            return Some(Msg::new().msg(2, Msg::new().int(1, FEATURES)));
        }
        if let Some(ping) = proto::sub(&f, 8) {
            return Some(Msg::new().msg(9, Msg::new().int(1, proto::int(&ping, 1).unwrap_or(0))));
        }
        if let Some(start) = proto::sub(&f, 40) {
            seen.on = Some(proto::int(&start, 1).unwrap_or(0) != 0);
        }
        if let Some(v) = proto::sub(&f, 50) {
            let max = proto::int(&v, 6).unwrap_or(0);
            if max > 0 {
                seen.volume = Some((proto::int(&v, 7).unwrap_or(0).min(max), max));
            }
            seen.muted = Some(proto::int(&v, 8).unwrap_or(0) != 0);
        }
        if let Some(app) = proto::sub(&f, 20).and_then(|ime| proto::sub(&ime, 1)).and_then(|info| proto::text(&info, 12)) {
            seen.package = Some(app).filter(|p| !p.is_empty());
        }
        if let Some(e) = proto::sub(&f, 3) {
            drop(seen);
            host::log("warn", &format!("the TV answered an error ({:?})", proto::int(&e, 1)));
        }
        None
    }

    /// The remote, opened again when it was lost or went silent; ready once the TV made it active.
    fn remote(&self) -> Result<u32> {
        if let Some(sub) = self.remote.borrow().as_ref().map(|r| r.sub) {
            if self.seen.borrow().active && host::now() - self.seen.borrow().heard < SILENT_S {
                return Ok(sub);
            }
        }
        self.drop_remote();
        let sub = host::subscribe_tls(&format!("tls://{}:{REMOTE_PORT}", self.host), &self.certificate, &self.key).map_err(|e| match e {
            // The TV refuses the certificate: it no longer knows Breezone (paired again elsewhere,
            // its service cleared).
            Error::Unreachable(m) if m.contains("alert") => Error::Invalid("the TV no longer knows Breezone: remove the source and add it again".into()),
            e => e,
        })?;
        *self.remote.borrow_mut() = Some(Remote { sub, buf: vec![] });
        let until = host::now() + i64::from(ANSWER_MS / 1000);
        while !self.seen.borrow().active {
            let data = match host::receive(sub, ANSWER_MS) {
                Ok(d) => d,
                Err(e) => {
                    self.drop_remote();
                    return Err(e);
                }
            };
            self.feed(&data)?;
            if host::now() > until && !self.seen.borrow().active {
                self.drop_remote();
                return Err(Error::Unreachable("timeout".into()));
            }
        }
        Ok(sub)
    }

    fn send(&self, message: Msg) -> Result<()> {
        let sub = self.remote()?;
        if host::send(sub, &message.framed()).is_ok() {
            return Ok(());
        }
        self.drop_remote();
        host::send(self.remote()?, &message.framed())
    }

    fn key(&self, code: u64) -> Result<()> {
        self.send(Msg::new().msg(10, Msg::new().int(1, code).int(2, SHORT)))
    }

    fn state(&self) -> State {
        let mut s = State::new();
        // A TV the remote no longer reaches is in deep standby (or unplugged).
        if self.remote().is_err() {
            s.insert("on".into(), json!(false));
            return s;
        }
        let seen = self.seen.borrow();
        s.insert("on".into(), json!(seen.on.unwrap_or(true)));
        if let Some((level, max)) = seen.volume {
            s.insert("volume".into(), json!((level * 100 + max / 2) / max));
        }
        if let Some(m) = seen.muted {
            s.insert("muted".into(), json!(m));
        }
        if let Some(p) = &seen.package {
            let name = APPS.iter().find(|(_, _, pkg)| pkg == p).map_or(p.as_str(), |(n, _, _)| n);
            s.insert("app".into(), json!(name));
        }
        s.insert("apps".into(), json!(APPS.iter().map(|(n, _, _)| n).collect::<Vec<_>>()));
        if let Some(model) = self.model() {
            s.insert("model".into(), json!(model));
        }
        s
    }

    fn model(&self) -> Option<String> {
        let seen = self.seen.borrow();
        match (&seen.vendor, &seen.model) {
            (Some(v), Some(m)) if m.to_lowercase().starts_with(&v.to_lowercase()) => Some(m.clone()),
            (Some(v), Some(m)) => Some(format!("{v} {m}")),
            (None, Some(m)) => Some(m.clone()),
            (Some(v), None) => Some(v.clone()),
            (None, None) => None,
        }
    }
}

impl Driver for AndroidTv {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid TV address".into()));
        }
        let secret = secret.unwrap_or(Value::Null);
        let (Some(certificate), Some(key)) = (secret["certificate"].as_str(), secret["key"].as_str()) else {
            return Err(Error::Invalid("the TV is not paired with Breezone yet: add it again".into()));
        };
        let device_id = config["device_id"].as_str().filter(|d| !d.is_empty()).map(str::to_string);
        Ok(AndroidTv { host: host_, device_id, certificate: certificate.into(), key: key.into(), remote: RefCell::new(None), seen: RefCell::new(Seen::default()) })
    }

    fn describe(&self) -> Result<Described> {
        // A TV in standby still has its source: described without what it would have said.
        let _ = self.remote();
        let model = self.model().unwrap_or_else(|| "Android TV".into());
        Ok(Described {
            model: model.clone(),
            firmware: None,
            devices: vec![device("tv", "media.tv", &["media.tv@1"], format!("Téléviseur {model}"))],
            identity: self.device_id.clone(),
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
                    let reached = self.remote().is_ok();
                    let is_on = reached && self.seen.borrow().on.unwrap_or(true);
                    if on && !reached {
                        return Err(Error::Unreachable(
                            "the TV is in deep standby: turn on its network standby (TCL: Settings › System › Power › Screenless service) to turn it on from Breezone".into(),
                        ));
                    }
                    if on != is_on {
                        self.key(KEY_POWER)?;
                        self.seen.borrow_mut().on = Some(on);
                    }
                    if !on {
                        return Ok(());
                    }
                }
                if let Some(target) = params.get("volume").and_then(Value::as_i64) {
                    self.remote()?;
                    let (level, max) = self.seen.borrow().volume.ok_or_else(|| Error::Unsupported("the TV does not tell its volume".into()))?;
                    // No absolute volume in this protocol: the keys, one step each.
                    let wanted = (target.clamp(0, 100) as u64 * max + 50) / 100;
                    let (code, steps) = if wanted > level { (KEY_VOLUME_UP, wanted - level) } else { (KEY_VOLUME_DOWN, level - wanted) };
                    for _ in 0..steps.min(100) {
                        self.key(code)?;
                    }
                    self.seen.borrow_mut().volume = Some((wanted, max));
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    self.remote()?;
                    if self.seen.borrow().muted != Some(m) {
                        self.key(KEY_MUTE)?;
                        self.seen.borrow_mut().muted = Some(m);
                    }
                }
                Ok(())
            }
            "launch_app" => {
                let wanted = params.get("app").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`app` is required".into()))?;
                let (_, link, package) = APPS.iter().find(|(n, _, _)| *n == wanted).ok_or_else(|| Error::Invalid(format!("unknown app {wanted}")))?;
                self.send(Msg::new().msg(90, Msg::new().str(1, link)))?;
                self.seen.borrow_mut().package = Some((*package).to_string());
                Ok(())
            }
            "key" => {
                let key = params.get("key").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`key` is required".into()))?;
                let (_, code) = BUTTONS.iter().find(|(k, _)| *k == key).ok_or_else(|| Error::Invalid(format!("unknown key {key}")))?;
                self.key(*code)
            }
            _ => Err(Error::Unsupported(format!("media.tv.{action}"))),
        }
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.remote.borrow().as_ref().is_some_and(|r| r.sub == subscription) {
            self.feed(data)?;
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let reached = match self.remote() {
            Ok(_) => "ready".to_string(),
            Err(e) => e.to_string(),
        };
        let seen = self.seen.borrow();
        Ok(json!({
            "remote": reached,
            "on": seen.on, "volume": seen.volume, "muted": seen.muted, "package": seen.package,
            "vendor": seen.vendor, "model": seen.model,
        }))
    }

    fn close(&self) {
        self.drop_remote();
    }

    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        // Found only as it announces its remote service by mDNS.
        let a = announced?;
        let name = a["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Android TV").to_string();
        let id = a["txt"]["bt"].as_str().map(|v| v.trim_end_matches('\0').trim().to_ascii_lowercase()).filter(|v| !v.is_empty());
        Some(Found { model: name, note: Some("saisissez le code affiché par le téléviseur pour l'ajouter".into()), device_id: id, ..Found::default() })
    }

    /// `start` (the TV shows a code), then `finish` with that code, or `cancel`.
    fn pair(step: &str, input: Value) -> Result<Paired> {
        let lang = input["lang"].as_str().unwrap_or("fr").to_string();
        let host_ = input["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid address".into()))?.to_string();
        match step {
            "start" => {
                // A pairing left half-done keeps the TV busy: the previous one is dropped first.
                STARTED.with(|s| s.borrow_mut().take());
                let p = Pairing::start(&host_, &lang).map_err(|e| match e {
                    Error::Unreachable(_) => Error::Unreachable(say(
                        &lang,
                        "Le téléviseur ne répond pas : vérifiez qu'il est allumé, sur le même réseau, et que le service « Android TV Remote Service » est présent.",
                        "The TV does not answer: check it is on, on the same network, and has the « Android TV Remote Service ».",
                        "El televisor no responde: compruebe que está encendido, en la misma red, y que tiene el servicio «Android TV Remote Service».",
                    )),
                    e => e,
                })?;
                STARTED.with(|s| *s.borrow_mut() = Some(p));
                Ok(Paired::Next)
            }
            "cancel" => {
                STARTED.with(|s| s.borrow_mut().take());
                Ok(Paired::Next)
            }
            "finish" => {
                let code = pairing_code(input["code"].as_str().unwrap_or_default()).ok_or_else(|| {
                    Error::Invalid(say(
                        &lang,
                        "Le code du téléviseur a 6 caractères, chiffres et lettres de A à F.",
                        "The TV's code has 6 characters, digits and letters A to F.",
                        "El código del televisor tiene 6 caracteres, cifras y letras de la A a la F.",
                    ))
                })?;
                let mut p = STARTED.with(|s| s.borrow_mut().take()).filter(|p| p.host == host_).ok_or_else(|| {
                    Error::Invalid(say(
                        &lang,
                        "L'appairage n'est plus en cours : recommencez pour afficher un nouveau code.",
                        "The pairing is no longer going on: start again to show a new code.",
                        "El emparejamiento ya no está en curso: vuelva a empezar para mostrar un código nuevo.",
                    ))
                })?;
                let Some(secret) = p.secret(&code)? else {
                    // A mistyped code, told before anything is sent: the TV still waits for the right one.
                    STARTED.with(|s| *s.borrow_mut() = Some(p));
                    return Err(Error::Invalid(say(
                        &lang,
                        "Ce n'est pas le code affiché par le téléviseur.",
                        "This is not the code the TV shows.",
                        "Este no es el código que muestra el televisor.",
                    )));
                };
                p.finish(&secret, &lang)?;
                let mut config = json!({"host": host_});
                if let Some(id) = input["device_id"].as_str().filter(|d| !d.is_empty()) {
                    config["device_id"] = json!(id);
                }
                let secret = json!({"certificate": p.certificate, "key": p.key});
                Ok(Paired::Done(PairedSource { config: config.to_string(), secret: secret.to_string(), name: "Android TV".into() }))
            }
            other => Err(Error::Unsupported(format!("unknown step {other}"))),
        }
    }
}

module!(AndroidTv);
