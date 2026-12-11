//! Ecovacs Deebot robot vacuums, through the account of the Ecovacs Home app.
//!
//! The account signs in as the app does (`user/login` on `gl-{country}-api.ecovacs.com`, the
//! password as its MD5, the request signed with the app's key); Ecovacs may first ask to confirm
//! the new device with a code it e-mails (`user/verifyDevice`). The account's token is kept, not
//! the password: from it, `getAuthCode` then `loginByItToken` on `portal-{continent}.ecouser.net`
//! give the session (7 days) with which the robots are listed and driven
//! (`api/iot/devmanager.do`, the JSON commands of the app: `getCleanInfo`, `clean`, `charge`…).
//!
//! The robots are only reached through the Ecovacs cloud: they have no local interface. The
//! commands and fan speeds of each model come from the table of Home Assistant's library
//! (`classes.txt`: the model's class, then 0/1/3 for `clean`/`clean_V2`/`clean_V2` with
//! `getCleanInfo_V2`, then the number of fan speeds); the mowers and the older robots (XML) are
//! listed with the account, not driven.

mod crypt;

use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Map, Result, Service, State, Value};
use md5::{Digest, Md5};
use std::cell::RefCell;
use std::collections::BTreeMap;

const TIMEOUT_MS: u32 = 20_000;
pub const TRAIT: &str = "vacuum";
const CLIENT_KEY: &str = "1520391301804";
const CLIENT_SECRET: &str = "6c319b2a5cd3e66e39159c2e28f2fce9";
const AUTH_CLIENT_KEY: &str = "1520391491841";
const AUTH_CLIENT_SECRET: &str = "77ef58ce3afbe337da74aa8c5ab963a9";
const REALM: &str = "ecouser.net";
const APP_VERSION: &str = "3.14.0";
const USER_AGENT: &str = "Dalvik/2.1.0 (Linux; U; Android 5.1.1; A5010 Build/LMY48Z)";
const CLASSES: &str = include_str!("classes.txt");

/// The countries of each server of Ecovacs (`ww` for the others).
const EU: &str = "AD AL AT AX BA BE BG BY CH CY CZ DE DK EE ES FI FO FR GB GG GI GR HR HU IE IM IS IT JE LI LT LU LV MC MD ME MK MT NL NO PL PT RO RS RU SE SI SJ SK SM UA VA";
const AS: &str = "AE AF AM AZ BD BH BN BT CC CX GE HK ID IL IN IO IQ IR JO JP KG KH KP KR KW KZ LA LB LK MM MN MO MV MY NP OM PH PK PS QA SA SG SY TH TJ TM TR TW UZ VN YE";
const NA: &str = "AG AI AW BB BL BM BQ BS BZ CA CR CU CW DM DO GD GL GP GT HN HT JM KN KY LC MF MQ MS MX NI PA PM PR SV SX TC TT US VC VG VI";

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn md5_hex(data: &[u8]) -> String {
    hex(&Md5::digest(data))
}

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

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn query(pairs: &[(String, String)]) -> String {
    pairs.iter().map(|(k, v)| format!("{k}={}", url_encode(v))).collect::<Vec<_>>().join("&")
}

fn pairs(p: &[(&str, &str)]) -> Vec<(String, String)> {
    p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Signs the parameters as the app does: md5(key + the sorted `k=v` of the parameters and of
/// `extra` + secret), then adds the signature and the key.
pub fn sign(params: &mut Vec<(String, String)>, extra: &[(String, String)], key: &str, secret: &str) {
    let mut all: BTreeMap<&str, &str> = extra.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    for (k, v) in params.iter() {
        all.insert(k, v);
    }
    let text: String = all.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let signature = md5_hex(format!("{key}{text}{secret}").as_bytes());
    params.push(("authSign".into(), signature));
    params.push(("authAppkey".into(), key.into()));
}

// ---------------------------------------------------------------- account

/// The servers of an account's country, and the id Breezone has as a device of the account.
#[derive(Debug, Clone)]
pub struct Cloud {
    /// ISO 3166 code, upper case.
    pub country: String,
    pub device_id: String,
}

/// A session of the portal, with which the robots are listed and driven.
#[derive(Debug, Clone, PartialEq)]
pub struct Portal {
    pub token: String,
    pub user_id: String,
    pub expires: i64,
}

impl Portal {
    fn of(v: &Value) -> Option<Portal> {
        Some(Portal { token: v["token"].as_str()?.into(), user_id: v["user_id"].as_str()?.into(), expires: v["expires"].as_i64()? })
    }

    fn to_json(&self) -> Value {
        json!({"token": self.token, "user_id": self.user_id, "expires": self.expires})
    }
}

/// What the sign-in gives.
pub enum SignIn {
    /// The account's token and id.
    Done(String, String),
    /// Ecovacs asks to confirm this new device with a code.
    Confirm,
}

impl Cloud {
    fn china(&self) -> bool {
        self.country == "CN"
    }

    /// The country as Ecovacs names it.
    fn ecovacs_country(&self) -> &str {
        if self.country == "GB" {
            "UK"
        } else {
            &self.country
        }
    }

    fn gl(&self, api: &str) -> String {
        let c = self.ecovacs_country().to_lowercase();
        let tld = if self.china() { c.as_str() } else { "com" };
        format!("https://gl-{c}-{api}.ecovacs.{tld}")
    }

    pub fn portal_url(&self) -> String {
        if self.china() {
            return "https://portal.ecouser.net".into();
        }
        let c = self.country.as_str();
        let continent = [("eu", EU), ("as", AS), ("na", NA)].iter().find(|(_, l)| l.split(' ').any(|x| x == c)).map_or("ww", |(n, _)| n);
        format!("https://portal-{continent}.ecouser.net")
    }

    /// A signed call of the sign-in API: its `data` when `code` is `0000`.
    fn private(&self, endpoint: &str, params: &[(&str, &str)]) -> Result<std::result::Result<Value, (String, String)>> {
        let country = self.ecovacs_country().to_lowercase();
        let now = host::now();
        let mut p = pairs(params);
        p.push(("requestId".into(), md5_hex(&[now.to_be_bytes().as_slice(), &random::<8>()].concat())));
        p.push(("authTimespan".into(), (now * 1000).to_string()));
        p.push(("authTimeZone".into(), "GMT-8".into()));
        let meta = pairs(&[
            ("lang", "EN"),
            ("appCode", "global_e"),
            ("appVersion", APP_VERSION),
            ("channel", "google_play"),
            ("deviceType", "1"),
            ("country", &country),
            ("deviceId", &self.device_id),
        ]);
        sign(&mut p, &meta, CLIENT_KEY, CLIENT_SECRET);
        let url = format!("{}/v1/private/{country}/EN/{}/global_e/{APP_VERSION}/google_play/1/{endpoint}?{}", self.gl("api"), self.device_id, query(&p));
        coded(&url)
    }

    /// Signs in with the password (its MD5).
    pub fn sign_in(&self, email: &str, password_md5: &str) -> Result<SignIn> {
        let endpoint = if self.china() { "user/loginCheckMobile" } else { "user/login" };
        match self.private(endpoint, &[("account", email), ("password", password_md5)])? {
            Ok(d) => account_of(&d).map(|(t, u)| SignIn::Done(t, u)),
            Err((c, _)) if c == "1013" => Ok(SignIn::Confirm),
            Err((c, _)) if c == "1005" || c == "1010" => Err(Error::Invalid("e-mail ou mot de passe refusé par Ecovacs".into())),
            Err((c, m)) => Err(Error::Unreachable(format!("connexion Ecovacs refusée : {c} {m}"))),
        }
    }

    /// The e-mail, encrypted with the key Ecovacs gives.
    fn encrypted(&self, email: &str) -> Result<String> {
        let d = match self.private("common/getConfig", &[("keys", "PUBLIC.KEY.CONFIG")])? {
            Ok(d) => d,
            Err((c, m)) => return Err(Error::Unreachable(format!("Ecovacs ne donne pas sa clé : {c} {m}"))),
        };
        let value = d.as_array().into_iter().flatten().find(|e| e["key"] == "PUBLIC.KEY.CONFIG").and_then(|e| e["value"].as_str());
        let key = value.and_then(|v| serde_json::from_str::<Value>(v).ok()).and_then(|v| v["publicKey"].as_str().and_then(|k| STANDARD.decode(k).ok()));
        let key = key.ok_or_else(|| Error::Unreachable("Ecovacs ne donne pas sa clé".into()))?;
        let sealed = crypt::encrypt(&key, email.as_bytes()).map_err(Error::Unreachable)?;
        Ok(STANDARD.encode(sealed))
    }

    /// Asks Ecovacs to e-mail the code that confirms this device.
    pub fn send_code(&self, email: &str) -> Result<()> {
        let e = self.encrypted(email)?;
        match self.private("user/sendEmailVerifyCode", &[("encryptEmail", &e), ("verifyType", "EMAIL_VERIFY_DEVICE"), ("supportChar", "N"), ("isForce", "N")])? {
            Ok(_) => Ok(()),
            Err((c, m)) => Err(Error::Unreachable(format!("Ecovacs n'envoie pas de code : {c} {m}"))),
        }
    }

    /// Confirms this device with the code e-mailed: the account's token and id.
    pub fn confirm(&self, email: &str, code: &str) -> Result<(String, String)> {
        let e = self.encrypted(email)?;
        match self.private("user/verifyDevice", &[("encryptAccount", &e), ("backUpEmail", ""), ("verifyCode", code.trim()), ("model", "Pixel 7"), ("system", "Android 14")])? {
            Ok(d) => account_of(&d),
            Err((c, _)) if c == "1012" => Err(Error::Invalid("le code d'Ecovacs est refusé : videz « Code » et connectez à nouveau pour en recevoir un autre".into())),
            Err((c, m)) => Err(Error::Unreachable(format!("Ecovacs refuse le code : {c} {m}"))),
        }
    }

    /// A session of the portal from the account's token: `None` when the token is no longer
    /// taken.
    pub fn session(&self, access_token: &str, uid: &str) -> Result<Option<Portal>> {
        let mut p =
            pairs(&[("uid", uid), ("accessToken", access_token), ("bizType", "ECOVACS_IOT"), ("deviceId", &self.device_id), ("authTimespan", &(host::now() * 1000).to_string())]);
        sign(&mut p, &pairs(&[("openId", "global")]), AUTH_CLIENT_KEY, AUTH_CLIENT_SECRET);
        let code = match coded(&format!("{}/v1/global/auth/getAuthCode?{}", self.gl("openapi"), query(&p)))? {
            Ok(d) => d["authCode"].as_str().map(str::to_string).ok_or_else(|| Error::Unreachable("Ecovacs ne donne pas de code de session".into()))?,
            Err((c, m)) => {
                host::log("info", &format!("getAuthCode: {c} {m}"));
                return Ok(None);
            }
        };
        let body = json!({
            "edition": "ECOGLOBLE",
            "userId": uid,
            "token": code,
            "realm": REALM,
            "resource": self.device_id,
            "org": if self.china() { "ECOCN" } else { "ECOWW" },
            "last": "",
            "country": if self.china() { "Chinese" } else { self.ecovacs_country() },
            "todo": "loginByItToken",
        });
        for _ in 0..3 {
            let r = self.post("users/user.do", body.clone(), None, "")?;
            if r["result"] == "ok" {
                let token = r["token"].as_str().ok_or_else(|| Error::Unreachable("Ecovacs ne donne pas de session".into()))?;
                let user_id = r["userId"].as_str().unwrap_or(uid);
                let last = r["last"].as_str().and_then(|l| l.parse::<i64>().ok()).or_else(|| r["last"].as_i64()).unwrap_or(604_800_000);
                return Ok(Some(Portal { token: token.into(), user_id: user_id.into(), expires: host::now() + last / 1000 * 99 / 100 }));
            }
            if r["error"] != "set token error." {
                return Err(Error::Unreachable(format!("session Ecovacs refusée : {} {}", r["errno"], r["error"])));
            }
        }
        Err(Error::Unreachable("session Ecovacs refusée".into()))
    }

    /// A call of the portal (`api/{path}`), with the session when given.
    fn post(&self, path: &str, mut body: Value, portal: Option<&Portal>, query: &str) -> Result<Value> {
        if let Some(p) = portal {
            body["auth"] = json!({"with": "users", "userid": p.user_id, "realm": REALM, "token": p.token, "resource": self.device_id});
        }
        let q = if query.is_empty() { String::new() } else { format!("?{query}") };
        let url = format!("{}/api/{path}{q}", self.portal_url());
        let a = host::request("POST", &url, &[("Content-Type", "application/json"), ("User-Agent", USER_AGENT)], Some(body.to_string().as_bytes()), TIMEOUT_MS)?;
        serde_json::from_slice(&a.body).map_err(|_| Error::Unreachable(format!("Ecovacs : HTTP {} sans JSON", a.status)))
    }

    /// The account's devices, by id.
    pub fn devices(&self, portal: &Portal) -> Result<Map<String, Value>> {
        let mut all = Map::new();
        for (path, todo) in [("users/user.do", "GetDeviceList"), ("appsvr/app.do", "GetGlobalDeviceList")] {
            let r = self.post(path, json!({"userid": portal.user_id, "todo": todo}), Some(portal), "")?;
            for d in r["devices"].as_array().into_iter().flatten() {
                if let Some(did) = d["did"].as_str() {
                    all.insert(did.to_string(), d.clone());
                }
            }
        }
        Ok(all)
    }

    /// A command of the app to a robot: the `body` of its answer.
    pub fn command(&self, portal: &Portal, robot: &Robot, name: &str, data: Option<Value>) -> std::result::Result<Value, Refused> {
        let mut payload = json!({"header": {"pri": "1", "ts": host::now(), "tzm": 480, "ver": "0.0.50"}});
        if let Some(d) = data {
            payload["body"] = json!({ "data": d });
        }
        let body = json!({"cmdName": name, "payload": payload, "payloadType": "j", "td": "q", "toId": robot.did, "toRes": robot.resource, "toType": robot.class});
        let q = query(&pairs(&[("mid", &robot.class), ("did", &robot.did), ("td", "q"), ("u", &portal.user_id), ("cv", "1.67.3"), ("t", "a"), ("av", "1.3.1")]));
        let r = self.post("iot/devmanager.do", body, Some(portal), &q).map_err(Refused::Error)?;
        if r["ret"] == "ok" {
            return Ok(r["resp"]["body"].clone());
        }
        let errno = r["errno"].as_i64().or_else(|| r["errno"].as_str().and_then(|e| e.parse().ok())).unwrap_or(0);
        let error = r["error"].as_str().unwrap_or_default().to_string();
        Err(match errno {
            4200 => Refused::Error(Error::Unreachable(format!("{} est hors ligne", robot.name))),
            3 | 1001 | 1002 => Refused::Session,
            _ if error.to_lowercase().contains("token") || error.to_lowercase().contains("auth") => Refused::Session,
            _ => Refused::Error(Error::Unreachable(format!("{} refuse {name} : {errno} {error}", robot.name))),
        })
    }
}

/// Why a command did not pass.
#[derive(Debug)]
pub enum Refused {
    /// The session is no longer taken.
    Session,
    Error(Error),
}

/// The answer of the sign-in API: its `data` when `code` is `0000`.
fn coded(url: &str) -> Result<std::result::Result<Value, (String, String)>> {
    let a = host::request("GET", url, &[], None, TIMEOUT_MS)?;
    let v: Value = serde_json::from_slice(&a.body).map_err(|_| Error::Unreachable(format!("Ecovacs : HTTP {} sans JSON", a.status)))?;
    Ok(match v["code"].as_str() {
        Some("0000") => Ok(v["data"].clone()),
        c => Err((
            c.map(str::to_string).or_else(|| v["code"].as_i64().map(|n| n.to_string())).unwrap_or_else(|| a.status.to_string()),
            v["msg"].as_str().unwrap_or_default().to_string(),
        )),
    })
}

fn account_of(d: &Value) -> Result<(String, String)> {
    let token = d["accessToken"].as_str().ok_or_else(|| Error::Unreachable("Ecovacs ne donne pas de jeton".into()))?;
    let uid =
        d["uid"].as_str().map(str::to_string).or_else(|| d["uid"].as_i64().map(|n| n.to_string())).ok_or_else(|| Error::Unreachable("Ecovacs ne donne pas le compte".into()))?;
    Ok((token.into(), uid))
}

/// What the table knows of a model: (variant of the commands, number of fan speeds).
pub fn class_of(class: &str) -> Option<(u8, u8)> {
    CLASSES.split_whitespace().find(|e| e.len() > 2 && &e[..e.len() - 2] == class).map(|e| {
        let b = e.as_bytes();
        (b[b.len() - 2] - b'0', b[b.len() - 1] - b'0')
    })
}

/// The robots this module drives, by id, and the names of the other devices.
pub fn robots_of(devices: &Map<String, Value>) -> (Map<String, Value>, Vec<String>) {
    let mut robots = Map::new();
    let mut others = vec![];
    for (did, d) in devices {
        let name = ["nick", "deviceName", "name"].iter().find_map(|k| d[*k].as_str().filter(|n| !n.is_empty())).unwrap_or(did).to_string();
        let class = d["class"].as_str().unwrap_or_default();
        match class_of(class).filter(|_| d["company"] == "eco-ng") {
            Some((v, fans)) => {
                robots.insert(did.clone(), json!({"name": name, "class": class, "resource": d["resource"].as_str().unwrap_or_default(), "v": v, "fans": fans}));
            }
            None => others.push(name),
        }
    }
    (robots, others)
}

fn country_of(a: &Value) -> String {
    a["country"].as_str().map(|c| c.trim().to_uppercase()).filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase())).unwrap_or_else(|| "FR".into())
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("ecovacs")?;
        let email = a["email"].as_str().map(str::trim).filter(|e| !e.is_empty()).ok_or_else(|| Error::Invalid("l'e-mail du compte Ecovacs est requis".into()))?.to_string();
        let country = country_of(&a);
        let code = a["code"].as_str().map(str::trim).filter(|c| !c.is_empty());
        let same = a["email_used"].as_str() == Some(&email) && a["country_used"].as_str() == Some(&country);
        let device_id = a["device_id"].as_str().filter(|d| d.len() == 32 && same).map_or_else(|| hex(&random::<16>()), str::to_string);
        let cloud = Cloud { country: country.clone(), device_id };
        // Only the MD5 of the password is kept, as Ecovacs asks for it.
        let hash = match a["password"].as_str().filter(|p| !p.is_empty()) {
            Some(p) => Some(md5_hex(p.as_bytes())),
            None => a["password_md5"].as_str().filter(|_| same).map(str::to_string),
        };
        let kept = |cloud: &Cloud, hash: &Option<String>| json!({"password": null, "code": null, "password_md5": hash, "device_id": cloud.device_id, "email_used": email, "country_used": country});

        let mut account = match code {
            Some(c) => Some(cloud.confirm(&email, c)?),
            None if same => a["access_token"].as_str().zip(a["uid"].as_str()).map(|(t, u)| (t.to_string(), u.to_string())),
            None => None,
        };
        let mut portal = match &account {
            Some((t, u)) => cloud.session(t, u)?,
            None => None,
        };
        if portal.is_none() {
            let Some(h) = &hash else {
                return Err(Error::Invalid("la session Ecovacs a expiré : saisissez à nouveau le mot de passe".into()));
            };
            match cloud.sign_in(&email, h)? {
                SignIn::Done(t, u) => {
                    portal = cloud.session(&t, &u)?;
                    account = Some((t, u));
                }
                SignIn::Confirm => {
                    cloud.send_code(&email)?;
                    host::account_update(&kept(&cloud, &hash))?;
                    return Err(Error::Invalid(
                        "Ecovacs demande de confirmer ce nouvel appareil : saisissez le code reçu par e-mail dans « Code », puis connectez à nouveau".into(),
                    ));
                }
            }
        }
        let (Some((token, uid)), Some(portal)) = (account, portal) else {
            return Err(Error::Unreachable("Ecovacs refuse la session".into()));
        };
        let (robots, others) = robots_of(&cloud.devices(&portal)?);
        let names: Vec<Value> = robots.values().filter_map(|r| r["name"].as_str().map(|n| json!(n))).collect();
        let mut update = kept(&cloud, &hash);
        update["access_token"] = json!(token);
        update["uid"] = json!(uid);
        update["portal"] = portal.to_json();
        update["devices"] = Value::Object(robots);
        update["shown"] = json!({"devices": names, "not_handled": others});
        host::account_update(&update)
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

// ---------------------------------------------------------------- driver

/// The fan speeds, as Ecovacs numbers them.
const FANS: [(i64, &str); 4] = [(1000, "quiet"), (0, "standard"), (1, "max"), (2, "max_plus")];

/// The robot's error codes, as values of the trait (`other` for the rest).
const ERRORS: [(i64, &str); 13] = [
    (101, "low_battery"),
    (102, "wheels_suspended"),
    (103, "wheels_jammed"),
    (104, "cliff_sensor"),
    (105, "trapped"),
    (108, "side_brush_jammed"),
    (109, "main_brush_jammed"),
    (110, "no_dustbin"),
    (111, "bumper_stuck"),
    (112, "lidar_blocked"),
    (126, "no_water_tank"),
    (402, "wheels_suspended"),
    (408, "trapped"),
];

#[derive(Debug, Clone)]
pub struct Robot {
    pub did: String,
    pub name: String,
    pub class: String,
    pub resource: String,
    /// 1: `clean_V2`; 3: and `getCleanInfo_V2`.
    pub v: u8,
    pub fans: u8,
}

/// What a robot answered at a reading (the `data` of each command).
#[derive(Debug, Default)]
pub struct Reading {
    pub info: Value,
    pub charge: Value,
    pub battery: Value,
    pub error: Value,
    pub speed: Value,
    pub stats: Value,
}

/// The status of the trait.
pub fn status_of(r: &Reading) -> &'static str {
    let error = r.error["code"].as_array().and_then(|c| c.last()).and_then(Value::as_i64).unwrap_or(0);
    if (error != 0 && error != 100) || r.info["trigger"] == "alert" {
        return "error";
    }
    let motion = r.info["cleanState"]["motionState"].as_str();
    match (r.info["state"].as_str(), motion) {
        (Some("clean" | "washing"), Some("working")) => "cleaning",
        (Some("clean" | "washing"), Some("pause")) => "paused",
        (Some("clean" | "washing"), Some("goCharging")) | (Some("goCharging"), _) => "returning",
        _ if r.charge["isCharging"] == 1 => "docked",
        _ => "idle",
    }
}

/// The state of the trait.
pub fn state_of(r: &Reading, fans: u8) -> State {
    let mut out = Map::new();
    out.insert("status".into(), json!(status_of(r)));
    if let Some(b) = r.battery["value"].as_i64() {
        out.insert("battery".into(), json!(b.clamp(0, 100)));
    }
    let table = &FANS[..usize::from(fans).min(4)];
    if !table.is_empty() {
        if let Some((_, n)) = r.speed["speed"].as_i64().and_then(|s| table.iter().find(|(c, _)| *c == s)) {
            out.insert("fan_speed".into(), json!(n));
        }
        out.insert("fan_speeds".into(), json!(table.iter().map(|(_, n)| *n).collect::<Vec<_>>()));
    }
    match r.error["code"].as_array().and_then(|c| c.last()).and_then(Value::as_i64) {
        None | Some(0) | Some(100) => {}
        Some(e) => {
            out.insert("error".into(), json!(ERRORS.iter().find(|(c, _)| *c == e).map_or("other", |(_, t)| t)));
            out.insert("error_code".into(), json!(e));
        }
    }
    if let Some(a) = r.stats["area"].as_f64() {
        out.insert("area".into(), json!(a));
    }
    if let Some(t) = r.stats["time"].as_i64() {
        out.insert("duration".into(), json!(t / 60));
    }
    out
}

/// What the app sends for an action of the trait: the command and its data.
pub fn command_of(action: &str, params: &State, v: u8, fans: u8, paused: bool) -> Result<(&'static str, Value)> {
    let v2 = v & 1 == 1;
    let clean = if v2 { "clean_V2" } else { "clean" };
    let act = |a: &str| match (v2, a) {
        (false, "start") => json!({"act": "start", "type": "auto"}),
        (false, a) => json!({ "act": a }),
        (true, "start") => json!({"act": "start", "content": {"type": "auto"}}),
        (true, "resume") => json!({"act": "resume", "content": {}}),
        (true, a) => json!({"act": a, "content": {"type": ""}}),
    };
    Ok(match action {
        "start" => (clean, act(if paused { "resume" } else { "start" })),
        "pause" => (clean, act("pause")),
        "stop" => (clean, act("stop")),
        "dock" => ("charge", json!({"act": "go"})),
        "locate" => ("playSound", json!({"count": 1, "sid": 30})),
        "set" => {
            let wanted = params.get("fan_speed").and_then(Value::as_str).ok_or_else(|| Error::Invalid("puissance manquante".into()))?;
            let code =
                FANS[..usize::from(fans).min(4)].iter().find(|(_, n)| *n == wanted).map(|(c, _)| *c).ok_or_else(|| Error::Invalid(format!("puissance inconnue : {wanted}")))?;
            ("setSpeed", json!({ "speed": code }))
        }
        _ => return Err(Error::Unsupported(format!("{TRAIT}.{action}"))),
    })
}

pub struct Ecovacs {
    /// The session made by the driver when the account's one expired, with the account id it
    /// belongs to.
    portal: RefCell<Option<(String, Portal)>>,
    /// The status of each robot at the last reading.
    last: RefCell<BTreeMap<String, String>>,
}

impl Ecovacs {
    fn account() -> Result<Value> {
        host::account("ecovacs").map_err(|_| Error::Invalid("connectez le compte Ecovacs dans Réglages › Comptes et services".into()))
    }

    fn robots(a: &Value) -> Vec<Robot> {
        a["devices"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(did, r)| Robot {
                did: did.clone(),
                name: r["name"].as_str().unwrap_or(did).to_string(),
                class: r["class"].as_str().unwrap_or_default().to_string(),
                resource: r["resource"].as_str().unwrap_or_default().to_string(),
                v: r["v"].as_u64().unwrap_or(0) as u8,
                fans: r["fans"].as_u64().unwrap_or(4) as u8,
            })
            .collect()
    }

    fn cloud(a: &Value) -> Result<Cloud> {
        let device_id = a["device_id"].as_str().ok_or_else(|| Error::Invalid("connectez à nouveau le compte Ecovacs".into()))?;
        Ok(Cloud { country: a["country_used"].as_str().map_or_else(|| country_of(a), str::to_string), device_id: device_id.into() })
    }

    /// The session to use: the account's while it lasts, else one made from its token.
    fn portal(&self, a: &Value, cloud: &Cloud, renew: bool) -> Result<Portal> {
        let uid = a["uid"].as_str().unwrap_or_default().to_string();
        let now = host::now();
        if !renew {
            if let Some((u, p)) = self.portal.borrow().as_ref() {
                if *u == uid && p.expires > now {
                    return Ok(p.clone());
                }
            }
            if let Some(p) = Portal::of(&a["portal"]).filter(|p| p.expires > now) {
                return Ok(p);
            }
        }
        let token = a["access_token"].as_str().ok_or_else(|| Error::Invalid("connectez à nouveau le compte Ecovacs".into()))?;
        let p = cloud.session(token, &uid)?.ok_or_else(|| Error::Invalid("la session Ecovacs a expiré : connectez à nouveau le compte".into()))?;
        *self.portal.borrow_mut() = Some((uid, p.clone()));
        Ok(p)
    }

    /// A command, with a new session when the one used is refused.
    fn command(&self, a: &Value, cloud: &Cloud, robot: &Robot, name: &str, data: Option<Value>) -> Result<Value> {
        let p = self.portal(a, cloud, false)?;
        match cloud.command(&p, robot, name, data.clone()) {
            Ok(v) => Ok(v),
            Err(Refused::Error(e)) => Err(e),
            Err(Refused::Session) => {
                let p = self.portal(a, cloud, true)?;
                cloud.command(&p, robot, name, data).map_err(|e| match e {
                    Refused::Session => Error::Invalid("la session Ecovacs est refusée : connectez à nouveau le compte".into()),
                    Refused::Error(e) => e,
                })
            }
        }
    }

    fn reading(&self, a: &Value, cloud: &Cloud, r: &Robot) -> Result<Reading> {
        let data = |name: &str| self.command(a, cloud, r, name, None).map(|b| b["data"].clone());
        let info = data(if r.v & 2 == 2 { "getCleanInfo_V2" } else { "getCleanInfo" })?;
        let other = |name: &str| data(name).unwrap_or(Value::Null);
        Ok(Reading { info, charge: other("getChargeState"), battery: other("getBattery"), error: other("getError"), speed: other("getSpeed"), stats: other("getStats") })
    }
}

impl Driver for Ecovacs {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Ecovacs { portal: RefCell::new(None), last: RefCell::new(BTreeMap::new()) })
    }

    fn describe(&self) -> Result<Described> {
        let devices = Self::robots(&Self::account()?).into_iter().map(|r| device(r.did, TRAIT, &["vacuum@1"], r.name)).collect();
        Ok(Described { model: "Ecovacs".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let a = Self::account()?;
        let cloud = Self::cloud(&a)?;
        let mut out = vec![];
        for r in Self::robots(&a) {
            match self.reading(&a, &cloud, &r) {
                Ok(reading) => {
                    let s = state_of(&reading, r.fans);
                    if let Some(st) = s.get("status").and_then(Value::as_str) {
                        self.last.borrow_mut().insert(r.did.clone(), st.to_string());
                    }
                    out.push((r.did, s));
                }
                Err(e @ Error::Invalid(_)) => return Err(e),
                Err(e) => host::log("info", &format!("{}: {e:?}", r.did)),
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != TRAIT {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}")));
        }
        let a = Self::account()?;
        // Only a robot of this account.
        let r = Self::robots(&a).into_iter().find(|r| r.did == reference).ok_or_else(|| Error::Invalid(format!("{reference} : inconnu de ce compte")))?;
        let paused = self.last.borrow().get(reference).is_some_and(|s| s == "paused");
        let (name, data) = command_of(action, params, r.v, r.fans, paused)?;
        let body = self.command(&a, &Self::cloud(&a)?, &r, name, Some(data))?;
        match body["code"].as_i64() {
            Some(0) | None => Ok(()),
            Some(c) => Err(Error::Invalid(format!("{} refuse {name} : {c} {}", r.name, body["msg"].as_str().unwrap_or_default()))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let a = Self::account().unwrap_or(Value::Null);
        Ok(json!({
            "robots": Self::robots(&a).len(),
            "server": Self::cloud(&a).map(|c| c.portal_url()).unwrap_or_default(),
            "session_renewed": self.portal.borrow().is_some(),
        }))
    }
}

module!(driver: Ecovacs, service: Account);

#[cfg(test)]
mod tests;
