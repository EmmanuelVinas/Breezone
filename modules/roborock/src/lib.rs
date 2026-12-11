//! Roborock robot vacuums, driven on the local network.
//!
//! The account (the Roborock app's e-mail, and the code Roborock e-mails) gives once each robot's
//! id (`duid`), name, model and local key: `getUrlByEmail` finds the account's region, a code is
//! e-mailed, then `api/v4/auth/email/login/code` (signed with a key the server gives) returns a
//! token and the `rriot` credentials, with which the home's robots are read
//! (`/v3/user/homes/{id}`, Hawk-signed). The token is kept to read the robots again; a new code
//! is asked when it is refused.
//!
//! The robots announce their id and address on UDP 58866; each is then reached on TCP 58867
//! (`frame`), with a hello, then the commands of the app (`get_status`, `app_start`…). Robots of
//! the newer protocols of the Roborock app (A01 washers, B01 Q7 and Q10) are listed with the
//! account, not driven.

mod frame;

use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Map, Result, Service, State, Value};
use frame::{Keys, Msg};
use hmac::{Hmac, Mac};
use md5::{Digest, Md5};
use sha2::Sha256;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const BASE_URLS: [&str; 4] = ["https://euiot.roborock.com", "https://usiot.roborock.com", "https://cniot.roborock.com", "https://ruiot.roborock.com"];
const TIMEOUT_MS: u32 = 15_000;
pub const TCP_PORT: u16 = 58867;
pub const ANNOUNCE_PORT: u16 = 58866;
const ANSWER_MS: u32 = 4_000;
/// A robot that failed is not tried again before this.
const RETRY_S: i64 = 60;
pub const TRAIT: &str = "vacuum";

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    if getrandom::fill(&mut b).is_err() {
        let t = host::now().to_be_bytes();
        for (i, x) in b.iter_mut().enumerate() {
            *x = t[i % 8] ^ (i as u8);
        }
    }
    b
}

fn random_u32(min: u32, max: u32) -> u32 {
    min + u32::from_be_bytes(random()) % (max - min)
}

fn md5_hex(data: &[u8]) -> String {
    Md5::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn form(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(k, v)| format!("{k}={}", url_encode(v))).collect::<Vec<_>>().join("&")
}

// ---------------------------------------------------------------- account

/// The `Authorization` of a request to the `rriot` server.
pub fn hawk(rriot: &Value, path: &str, ts: i64, nonce: &str) -> Option<String> {
    let (u, s, h) = (rriot["u"].as_str()?, rriot["s"].as_str()?, rriot["h"].as_str()?);
    let pre = format!("{u}:{s}:{nonce}:{ts}:{}::", md5_hex(path.as_bytes()));
    let mut mac = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(h.as_bytes()).ok()?;
    mac.update(pre.as_bytes());
    let mac = STANDARD.encode(mac.finalize().into_bytes());
    Some(format!("Hawk id=\"{u}\",s=\"{s}\",ts=\"{ts}\",nonce=\"{nonce}\",mac=\"{mac}\""))
}

/// The answer of the account server, its `data` when `code` is 200.
fn iot(method: &str, url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<std::result::Result<Value, (i64, String)>> {
    let mut h = headers.to_vec();
    if body.is_some() {
        h.push(("Content-Type", "application/x-www-form-urlencoded"));
    }
    let a = host::request(method, url, &h, body.map(str::as_bytes), TIMEOUT_MS)?;
    let v: Value = serde_json::from_slice(&a.body).map_err(|_| Error::Unreachable(format!("Roborock : HTTP {} sans JSON", a.status)))?;
    Ok(match v["code"].as_i64() {
        Some(200) => Ok(v["data"].clone()),
        c => Err((c.unwrap_or(i64::from(a.status)), v["msg"].as_str().unwrap_or_default().to_string())),
    })
}

/// The account's server, and its country (`FR`, `33`).
fn region(email: &str) -> Result<(String, String, String)> {
    for base in BASE_URLS {
        let url = format!("{base}/api/v1/getUrlByEmail?{}", form(&[("email", email), ("needtwostepauth", "false")]));
        match iot("POST", &url, &[], None) {
            Ok(Ok(d)) => {
                let text = |k: &str| d[k].as_str().map(str::to_string).or_else(|| d[k].as_i64().map(|n| n.to_string())).unwrap_or_default();
                if let Some(u) = d["url"].as_str().filter(|_| !text("country").is_empty()) {
                    return Ok((u.trim_end_matches('/').to_string(), text("country"), text("countrycode")));
                }
            }
            Ok(Err((2003, _))) => return Err(Error::Invalid("l'e-mail du compte Roborock n'est pas valable".into())),
            Ok(Err((c, m))) => host::log("info", &format!("{base}: {c} {m}")),
            Err(e) => host::log("info", &format!("{base}: {e:?}")),
        }
    }
    Err(Error::Invalid("aucun compte Roborock avec cet e-mail".into()))
}

/// The client id the server sees: the same for an e-mail each time.
fn client_id(email: &str) -> String {
    STANDARD.encode(Md5::digest(format!("{email}breezone").as_bytes()))
}

fn send_code(base: &str, email: &str) -> Result<()> {
    let cid = client_id(email);
    let h = [("header_clientid", cid.as_str()), ("header_clientlang", "fr")];
    match iot("POST", &format!("{base}/api/v4/email/code/send"), &h, Some(&form(&[("email", email), ("type", "login"), ("platform", "")])))? {
        Ok(_) => Ok(()),
        Err((9002, _)) => Err(Error::Invalid("Roborock refuse d'envoyer un autre code pour le moment : réessayez plus tard".into())),
        Err((c, m)) => Err(Error::Unreachable(format!("Roborock n'envoie pas de code : {c} {m}"))),
    }
}

/// The token and `rriot` credentials, from the code e-mailed.
fn login(base: &str, email: &str, code: &str, country: &str, country_code: &str) -> Result<(String, Value)> {
    let cid = client_id(email);
    let s: String = random::<16>().iter().map(|b| (b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"[(*b % 62) as usize]) as char).collect();
    let signed = iot("POST", &format!("{base}/api/v3/key/sign?s={s}"), &[("header_clientid", cid.as_str())], None)?;
    let k = signed.ok().and_then(|d| d["k"].as_str().map(str::to_string)).ok_or_else(|| Error::Unreachable("Roborock ne signe pas la connexion".into()))?;
    let (major, minor) = match iot("GET", &format!("{base}/api/v3/app/agreement/latest?country={}", url_encode(country)), &[("header_clientlang", "en")], None) {
        Ok(Ok(d)) => (d["majorVersion"].as_i64().unwrap_or(14), d["minorVersion"].as_i64().unwrap_or(0)),
        _ => (14, 0),
    };
    let (major, minor) = (major.to_string(), minor.to_string());
    let h = [
        ("header_clientid", cid.as_str()),
        ("x-mercy-ks", s.as_str()),
        ("x-mercy-k", k.as_str()),
        ("header_clientlang", "en"),
        ("header_appversion", "4.54.02"),
        ("header_phonesystem", "iOS"),
        ("header_phonemodel", "iPhone16,1"),
    ];
    let body = form(&[("country", country), ("countryCode", country_code), ("email", email), ("code", code.trim()), ("majorVersion", &major), ("minorVersion", &minor)]);
    match iot("POST", &format!("{base}/api/v4/auth/email/login/code"), &h, Some(&body))? {
        Ok(d) => {
            let token = d["token"].as_str().ok_or_else(|| Error::Unreachable("Roborock ne donne pas de jeton".into()))?;
            if d["rriot"]["r"]["a"].as_str().is_none() {
                return Err(Error::Unreachable("Roborock ne donne pas l'adresse de ses robots".into()));
            }
            Ok((token.to_string(), d["rriot"].clone()))
        }
        Err((2018, _)) => Err(Error::Invalid("le code de Roborock est refusé : videz « Code » pour en recevoir un nouveau".into())),
        Err((3009 | 3006, _)) => Err(Error::Invalid("acceptez les conditions d'utilisation dans l'appli Roborock, puis connectez à nouveau".into())),
        Err((c, m)) => Err(Error::Unreachable(format!("connexion Roborock refusée : {c} {m}"))),
    }
}

/// The robots of the account's home: `None` when the token is no longer taken.
fn home(base: &str, email: &str, token: &str, rriot: &Value) -> Result<Option<Value>> {
    let cid = client_id(email);
    let id = match iot("GET", &format!("{base}/api/v1/getHomeDetail"), &[("Authorization", token), ("header_clientid", cid.as_str())], None)? {
        Ok(d) => d["rrHomeId"].as_i64().ok_or_else(|| Error::Unreachable("Roborock ne donne pas la maison".into()))?,
        Err((2010, _)) => return Ok(None),
        Err((c, m)) => return Err(Error::Unreachable(format!("Roborock : {c} {m}"))),
    };
    let a = rriot["r"]["a"].as_str().ok_or_else(|| Error::Invalid("identifiants Roborock incomplets".into()))?.trim_end_matches('/');
    let path = format!("/v3/user/homes/{id}");
    let nonce: String = STANDARD.encode(random::<6>()).replace(['+', '/', '='], "x");
    let auth = hawk(rriot, &path, host::now(), &nonce).ok_or_else(|| Error::Invalid("identifiants Roborock incomplets".into()))?;
    let r = host::request("GET", &format!("{a}{path}"), &[("Authorization", auth.as_str())], None, TIMEOUT_MS)?;
    if r.status == 401 {
        return Ok(None);
    }
    let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
    if v["success"] != true {
        return Err(Error::Unreachable(format!("Roborock : HTTP {} pour la maison", r.status)));
    }
    Ok(Some(v["result"].clone()))
}

/// The robots this module drives, by id, and the names of the others.
pub fn robots_of(home: &Value) -> (Map<String, Value>, Vec<String>) {
    let products: BTreeMap<&str, &Value> = home["products"].as_array().into_iter().flatten().filter_map(|p| Some((p["id"].as_str()?, p))).collect();
    let mut robots = Map::new();
    let mut others = vec![];
    for d in home["devices"].as_array().into_iter().flatten().chain(home["receivedDevices"].as_array().into_iter().flatten()) {
        let (Some(duid), Some(key)) = (d["duid"].as_str(), d["localKey"].as_str()) else { continue };
        let name = d["name"].as_str().unwrap_or(duid).to_string();
        let product = d["productId"].as_str().and_then(|p| products.get(p));
        let category = product.and_then(|p| p["category"].as_str()).unwrap_or("robot.vacuum.cleaner");
        let pv = d["pv"].as_str().unwrap_or("1.0");
        if category == "robot.vacuum.cleaner" && pv == "1.0" && key.len() == 16 {
            robots.insert(duid.to_string(), json!({"name": name, "key": key, "model": product.and_then(|p| p["model"].as_str()).unwrap_or_default()}));
        } else {
            others.push(name);
        }
    }
    (robots, others)
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("roborock")?;
        let email = a["email"].as_str().map(str::trim).filter(|e| !e.is_empty()).ok_or_else(|| Error::Invalid("l'e-mail du compte Roborock est requis".into()))?;
        let code = a["code"].as_str().map(str::trim).filter(|c| !c.is_empty());
        let kept = match (a["base"].as_str(), a["token"].as_str(), a["rriot"].is_object(), a["email_used"].as_str() == Some(email)) {
            (Some(b), Some(t), true, true) if code.is_none() => Some((b.to_string(), t.to_string(), a["rriot"].clone())),
            _ => None,
        };
        let (base, token, rriot, read) = match kept {
            Some((base, token, rriot)) => {
                let read = home(&base, email, &token, &rriot)?;
                (base, token, rriot, read)
            }
            None => {
                let (base, country, country_code) = region(email)?;
                let Some(code) = code else {
                    send_code(&base, email)?;
                    return Err(Error::Invalid("Roborock a envoyé un code par e-mail : saisissez-le dans « Code », puis connectez à nouveau".into()));
                };
                let (token, rriot) = login(&base, email, code, &country, &country_code)?;
                let read = home(&base, email, &token, &rriot)?;
                (base, token, rriot, read)
            }
        };
        let Some(home) = read else {
            let (b, ..) = region(email)?;
            send_code(&b, email)?;
            return Err(Error::Invalid("la session Roborock a expiré : un nouveau code est envoyé par e-mail, saisissez-le dans « Code »".into()));
        };
        let (robots, others) = robots_of(&home);
        let names: Vec<Value> = robots.values().filter_map(|r| r["name"].as_str().map(|n| json!(n))).collect();
        host::account_update(&json!({
            "code": null,
            "base": base,
            "token": token,
            "rriot": rriot,
            "email_used": email,
            "devices": robots,
            "shown": {"devices": names, "not_handled": others},
        }))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

// ---------------------------------------------------------------- driver

/// The fan powers of a generation of robots, as values of the trait.
const FANS: [&[(i64, &str)]; 4] = [
    &[(101, "quiet"), (102, "balanced"), (103, "turbo"), (104, "max"), (105, "gentle"), (106, "auto"), (108, "max_plus")],
    &[(38, "quiet"), (60, "standard"), (77, "medium"), (90, "turbo")],
    &[(38, "quiet"), (60, "standard"), (75, "medium"), (100, "turbo")],
    &[(41, "gentle"), (50, "quiet"), (68, "standard"), (79, "medium"), (100, "turbo")],
];

/// The table a robot's fan power belongs to.
pub fn fans_of(power: i64) -> Option<&'static [(i64, &'static str)]> {
    FANS.iter().copied().find(|t| t.iter().any(|(c, _)| *c == power))
}

/// The status of the trait, from the robot's state code.
pub fn status_of(state: i64) -> &'static str {
    match state {
        1 | 4 | 5 | 7 | 11 | 16 | 17 | 18 | 29 | 6301..=6309 => "cleaning",
        6 | 15 | 26 | 6310 => "returning",
        8 | 22 | 23 | 25 | 100 => "docked",
        10 => "paused",
        9 | 12 => "error",
        _ => "idle",
    }
}

/// The robot's error codes, as values of the trait (`other` for the rest).
const ERRORS: [(i64, &str); 12] = [
    (1, "lidar_blocked"),
    (2, "bumper_stuck"),
    (3, "wheels_suspended"),
    (4, "cliff_sensor"),
    (5, "main_brush_jammed"),
    (6, "side_brush_jammed"),
    (7, "wheels_jammed"),
    (8, "trapped"),
    (9, "no_dustbin"),
    (12, "low_battery"),
    (13, "charging_error"),
    (15, "no_water_tank"),
];

/// The state of the trait, from `get_status`.
pub fn state_of(s: &Value) -> State {
    let mut out = Map::new();
    out.insert("status".into(), json!(status_of(s["state"].as_i64().unwrap_or(0))));
    if let Some(b) = s["battery"].as_i64() {
        out.insert("battery".into(), json!(b.clamp(0, 100)));
    }
    if let Some(p) = s["fan_power"].as_i64() {
        if let Some(t) = fans_of(p) {
            out.insert("fan_speed".into(), json!(t.iter().find(|(c, _)| *c == p).map(|(_, n)| *n)));
            out.insert("fan_speeds".into(), json!(t.iter().map(|(_, n)| *n).collect::<Vec<_>>()));
        }
    }
    match s["error_code"].as_i64() {
        Some(0) | None => {}
        Some(e) => {
            out.insert("error".into(), json!(ERRORS.iter().find(|(c, _)| *c == e).map_or("other", |(_, t)| t)));
            out.insert("error_code".into(), json!(e));
        }
    }
    if let Some(a) = s["clean_area"].as_f64() {
        out.insert("area".into(), json!((a / 100_000.0).round() / 10.0));
    }
    if let Some(t) = s["clean_time"].as_i64() {
        out.insert("duration".into(), json!(t / 60));
    }
    out
}

/// What the app sends for an action of the trait.
pub fn command_of(action: &str, params: &State, fan_power: Option<i64>) -> Result<(&'static str, Value)> {
    Ok(match action {
        "start" => ("app_start", json!([])),
        "pause" => ("app_pause", json!([])),
        "stop" => ("app_stop", json!([])),
        "dock" => ("app_charge", json!([])),
        "locate" => ("find_me", json!([])),
        "set" => {
            let wanted = params.get("fan_speed").and_then(Value::as_str).ok_or_else(|| Error::Invalid("puissance manquante".into()))?;
            let table = fan_power.and_then(fans_of).unwrap_or(FANS[0]);
            let code = table.iter().find(|(_, n)| *n == wanted).map(|(c, _)| *c).ok_or_else(|| Error::Invalid(format!("puissance inconnue : {wanted}")))?;
            ("set_custom_mode", json!([code]))
        }
        _ => return Err(Error::Unsupported(format!("{TRAIT}.{action}"))),
    })
}

#[derive(Debug, Clone)]
struct Robot {
    duid: String,
    name: String,
    key: String,
}

struct Link {
    subscription: u32,
    version: [u8; 3],
    connect_nonce: u32,
    ack_nonce: Option<u32>,
    seq: u32,
    buf: Vec<u8>,
}

impl Link {
    fn keys<'a>(&self, key: &'a str) -> Keys<'a> {
        Keys { local_key: key, connect_nonce: self.connect_nonce, ack_nonce: self.ack_nonce }
    }
}

pub struct Roborock {
    listening: Cell<Option<u32>>,
    /// Where each robot announced itself.
    heard: RefCell<BTreeMap<String, String>>,
    links: RefCell<BTreeMap<String, Link>>,
    failed: RefCell<BTreeMap<String, i64>>,
    /// The fan power each robot had at the last reading.
    fans: RefCell<BTreeMap<String, i64>>,
}

impl Roborock {
    fn robots(&self) -> Result<Vec<Robot>> {
        let a = host::account("roborock").map_err(|_| Error::Invalid("connectez le compte Roborock dans Réglages › Comptes et services".into()))?;
        Ok(a["devices"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(duid, r)| Some(Robot { duid: duid.clone(), name: r["name"].as_str().unwrap_or(duid).to_string(), key: r["key"].as_str()?.to_string() }))
            .collect())
    }

    fn listen(&self) {
        if self.listening.get().is_some() {
            return;
        }
        match host::listen_udp(ANNOUNCE_PORT) {
            Ok(s) => self.listening.set(Some(s)),
            Err(e) => host::log("info", &format!("announces not heard ({e:?})")),
        }
        // The addresses heard before a restart.
        for r in self.robots().unwrap_or_default() {
            if let Some(ip) = host::store_get(&format!("ip:{}", r.duid)).and_then(|b| String::from_utf8(b).ok()) {
                self.heard.borrow_mut().entry(r.duid).or_insert(ip);
            }
        }
    }

    fn heard_announce(&self, datagram: &[u8]) {
        let Some((duid, ip)) = frame::announce(datagram) else { return };
        // Only the robots of this account.
        if !self.robots().unwrap_or_default().iter().any(|r| r.duid == duid) {
            return;
        }
        if self.heard.borrow().get(&duid) != Some(&ip) {
            host::store_set(&format!("ip:{duid}"), Some(ip.as_bytes()));
            self.heard.borrow_mut().insert(duid.clone(), ip);
            if let Some(l) = self.links.borrow_mut().remove(&duid) {
                host::unsubscribe(l.subscription);
            }
            self.failed.borrow_mut().remove(&duid);
        }
    }

    /// The next message of the robot, deciphered.
    fn next(link: &mut Link, key: &str) -> Result<Msg> {
        for _ in 0..32 {
            let keys = link.keys(key);
            while let Some(m) = frame::next(&mut link.buf, &keys) {
                if let Some(m) = m {
                    return Ok(m);
                }
            }
            let piece = host::receive(link.subscription, ANSWER_MS)?;
            link.buf.extend(piece);
        }
        Err(Error::Invalid("rien de lisible : la clé locale n'est plus la bonne, connectez à nouveau le compte".into()))
    }

    /// A connection to the robot, with the hello of the first protocol it speaks.
    fn connect(&self, r: &Robot) -> Result<Link> {
        let ip = self.heard.borrow().get(&r.duid).cloned().ok_or_else(|| Error::Unreachable(format!("{} : pas encore entendu sur le réseau local", r.name)))?;
        let mut last = Error::Unreachable(format!("{} : ne répond pas", r.name));
        for version in [frame::V1, frame::L01] {
            let subscription = host::subscribe(&format!("tcp://{ip}:{TCP_PORT}"))?;
            let mut link = Link { subscription, version, connect_nonce: random_u32(10_000, 32_767), ack_nonce: None, seq: 1, buf: vec![] };
            let hello = Msg { version, seq: 1, random: link.connect_nonce, timestamp: host::now() as u32, protocol: frame::HELLO_REQUEST, payload: None };
            let done = host::send(subscription, &frame::build(&hello, &link.keys(&r.key))).and_then(|_| loop {
                let m = Self::next(&mut link, &r.key)?;
                if m.protocol == frame::HELLO_RESPONSE {
                    break Ok(m.random);
                }
            });
            match done {
                Ok(ack) => {
                    link.ack_nonce = Some(ack);
                    link.seq = 2;
                    return Ok(link);
                }
                Err(e) => {
                    host::unsubscribe(subscription);
                    last = e;
                }
            }
        }
        Err(last)
    }

    /// Sends a command of the app, and returns its result.
    fn call(&self, r: &Robot, method: &str, params: Value) -> Result<Value> {
        let link = self.links.borrow_mut().remove(&r.duid);
        let mut link = match link {
            Some(l) => l,
            None => {
                if self.failed.borrow().get(&r.duid).is_some_and(|at| host::now() - at < RETRY_S) {
                    return Err(Error::Unreachable(format!("{} : injoignable sur le réseau local", r.name)));
                }
                self.connect(r).inspect_err(|_| {
                    self.failed.borrow_mut().insert(r.duid.clone(), host::now());
                })?
            }
        };
        let id = random_u32(10_000, 32_767);
        let ts = host::now() as u32;
        let inner = json!({"id": id, "method": method, "params": params}).to_string();
        let payload = json!({"dps": {"101": inner}, "t": ts}).to_string();
        let m =
            Msg { version: link.version, seq: link.seq, random: random_u32(10_000, 99_999), timestamp: ts, protocol: frame::GENERAL_REQUEST, payload: Some(payload.into_bytes()) };
        link.seq = link.seq.wrapping_add(1);
        let answer = host::send(link.subscription, &frame::build(&m, &link.keys(&r.key))).and_then(|_| loop {
            let m = Self::next(&mut link, &r.key)?;
            let Some(p) = m.payload else { continue };
            let v: Value = serde_json::from_slice(&p).unwrap_or(Value::Null);
            let Some(text) = v["dps"]["102"].as_str() else { continue };
            let answer: Value = serde_json::from_str(text).unwrap_or(Value::Null);
            if answer["id"].as_u64() == Some(u64::from(id)) {
                break Ok(answer);
            }
        });
        match answer {
            Ok(a) => {
                self.links.borrow_mut().insert(r.duid.clone(), link);
                if let Some(e) = a.get("error").filter(|e| !e.is_null()) {
                    return Err(Error::Invalid(format!("{} refuse {method} : {e}", r.name)));
                }
                match &a["result"] {
                    Value::String(s) if s == "unknown_method" => Err(Error::Unsupported(format!("{} : {method}", r.name))),
                    v => Ok(v.clone()),
                }
            }
            Err(e) => {
                host::unsubscribe(link.subscription);
                self.failed.borrow_mut().insert(r.duid.clone(), host::now());
                Err(e)
            }
        }
    }
}

impl Driver for Roborock {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Roborock {
            listening: Cell::new(None),
            heard: RefCell::new(BTreeMap::new()),
            links: RefCell::new(BTreeMap::new()),
            failed: RefCell::new(BTreeMap::new()),
            fans: RefCell::new(BTreeMap::new()),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.listen();
        let devices = self.robots()?.into_iter().map(|r| device(r.duid, TRAIT, &["vacuum@1"], r.name)).collect();
        Ok(Described { model: "Roborock".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.listen();
        let mut out = vec![];
        for r in self.robots()? {
            if !self.heard.borrow().contains_key(&r.duid) {
                continue;
            }
            match self.call(&r, "get_status", json!([])) {
                Ok(v) => {
                    let s = if v.is_array() { &v[0] } else { &v };
                    if let Some(p) = s["fan_power"].as_i64() {
                        self.fans.borrow_mut().insert(r.duid.clone(), p);
                    }
                    out.push((r.duid.clone(), state_of(s)));
                }
                Err(e) => host::log("info", &format!("{}: {e:?}", r.duid)),
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != TRAIT {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}")));
        }
        // Only a robot of this account.
        let r = self.robots()?.into_iter().find(|r| r.duid == reference).ok_or_else(|| Error::Invalid(format!("{reference} : inconnu de ce compte")))?;
        let fan = self.fans.borrow().get(reference).copied();
        let (method, p) = command_of(action, params, fan)?;
        self.call(&r, method, p)?;
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if Some(subscription) == self.listening.get() {
            if let Some((_, datagram)) = host::heard(data) {
                self.heard_announce(datagram);
            }
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let robots = self.robots().unwrap_or_default();
        Ok(json!({
            "robots": robots.len(),
            "heard": self.heard.borrow().keys().filter(|d| robots.iter().any(|r| &r.duid == *d)).count(),
            "connected": self.links.borrow().len(),
            "listening": self.listening.get().is_some(),
        }))
    }

    fn close(&self) {
        for (_, l) in std::mem::take(&mut *self.links.borrow_mut()) {
            host::unsubscribe(l.subscription);
        }
    }
}

module!(driver: Roborock, service: Account);

#[cfg(test)]
mod tests;
