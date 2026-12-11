//! The Xiaomi account (the one of the Mi Home app), only for what the devices do not give on the
//! local network: the token that encrypts their messages, the names given in the app and their
//! address. As the token extractor of PiotrMachowski and `python-miio`:
//!
//!   GET  account.xiaomi.com/pass/serviceLogin?sid=xiaomiio&_json=true        → {_sign}
//!   POST account.xiaomi.com/pass/serviceLoginAuth2 (hash: MD5 of the password) → {ssecurity, userId, location}
//!   GET  location                                                             → cookie serviceToken
//!
//! (the answers start with `&&&START&&&`). When Xiaomi asks for a second factor, it gives a
//! `notificationUrl`: a code is sent by e-mail, then verified, and the end of the chain gives
//! `ssecurity` in the header `extension-pragma` and the service token at `sts.api.io.mi.com`.
//!
//! The calls to the API (`{server.}api.io.mi.com/app/v2/…`) are encrypted with RC4: the key is
//! sha256(ssecurity + nonce), the first 1024 bytes of its stream dropped; each parameter is
//! encrypted, and signed with sha1("POST&/path&k=v…&key") before and after. The `xiaomi` module
//! reads the tokens and drives the devices locally.

use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{host, json, module, Error, Map, Result, Service, Value};
use md5::{Digest, Md5};
use sha1::Sha1;
use sha2::Sha256;

const ACCOUNT: &str = "https://account.xiaomi.com";
/// The servers of Xiaomi, tried in this order when the form names none.
pub const SERVERS: [&str; 8] = ["de", "i2", "us", "ru", "sg", "cn", "tw", "in"];
const TIMEOUT_MS: u32 = 15_000;

pub fn md5_hex(data: &[u8]) -> String {
    Md5::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// RC4 with its first 1024 bytes dropped, as Xiaomi uses it.
pub fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut s: Vec<u8> = (0..=255).collect();
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    let mut next = || {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[i as usize]);
        s.swap(i as usize, j as usize);
        s[s[i as usize].wrapping_add(s[j as usize]) as usize]
    };
    for _ in 0..1024 {
        next();
    }
    data.iter().map(|b| b ^ next()).collect()
}

fn b64d(text: &str) -> Vec<u8> {
    STANDARD.decode(text).unwrap_or_default()
}

pub fn signed_nonce(ssecurity: &str, nonce: &str) -> String {
    let mut h = Sha256::new();
    h.update(b64d(ssecurity));
    h.update(b64d(nonce));
    STANDARD.encode(h.finalize())
}

/// sha1 of "POST&/path&k=v…&signed_nonce", in base64.
pub fn signature(path: &str, params: &[(String, String)], signed_nonce: &str) -> String {
    let mut parts = vec!["POST".to_string(), path.to_string()];
    parts.extend(params.iter().map(|(k, v)| format!("{k}={v}")));
    parts.push(signed_nonce.to_string());
    STANDARD.encode(Sha1::digest(parts.join("&").as_bytes()))
}

fn nonce() -> String {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b[..8]).expect("random bytes");
    b[8..].copy_from_slice(&((host::now() / 60) as u32).to_be_bytes());
    STANDARD.encode(b)
}

pub fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn query(fields: &[(&str, &str)]) -> String {
    fields.iter().map(|(k, v)| format!("{k}={}", url_encode(v))).collect::<Vec<_>>().join("&")
}

/// The JSON of an answer of the account's server, after its `&&&START&&&`.
fn account_json(body: &[u8]) -> Value {
    let text = String::from_utf8_lossy(body);
    breezone_module_sdk::serde_json::from_str(text.trim_start_matches("&&&START&&&")).unwrap_or_default()
}

/// The cookies of a session, as a browser keeps them (by name: the domains here are all Xiaomi's).
#[derive(Default)]
struct Jar(Vec<(String, String)>);

impl Jar {
    fn set(&mut self, name: &str, value: &str) {
        self.0.retain(|(n, _)| n != name);
        self.0.push((name.to_string(), value.to_string()));
    }

    fn keep(&mut self, a: &host::Answer) {
        for h in a.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie")) {
            let pair = h.value.split(';').next().unwrap_or_default();
            if let Some((n, v)) = pair.split_once('=') {
                let v = v.trim();
                if !v.is_empty() && v != "EXPIRED" && v != "deleted" {
                    self.set(n.trim(), v);
                }
            }
        }
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    fn header(&self) -> String {
        self.0.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("; ")
    }
}

fn header<'a>(a: &'a host::Answer, name: &str) -> Option<&'a str> {
    a.headers.iter().find(|h| h.name.eq_ignore_ascii_case(name)).map(|h| h.value.as_str())
}

/// A session with the account's server, under a device id of its own (the same for an e-mail,
/// so that a second factor once given is not asked again).
struct Session {
    jar: Jar,
    agent: String,
}

impl Session {
    fn new(email: &str) -> Session {
        let seed = md5_hex(email.to_lowercase().as_bytes());
        let letters = |range: std::ops::Range<usize>, base: u8, span: u8| -> String { seed.as_bytes()[range].iter().map(|b| (base + b % span) as char).collect() };
        let device_id = letters(0..16, b'a', 26);
        let agent = format!("{}-{} APP/com.xiaomi.mihome APPV/10.5.201", letters(0..18, b'a', 26), letters(18..31, b'A', 5));
        let mut jar = Jar::default();
        jar.set("sdkVersion", "accountsdk-18.8.15");
        jar.set("deviceId", &device_id);
        Session { jar, agent }
    }

    fn call(&mut self, method: &str, url: &str, body: Option<&str>) -> Result<host::Answer> {
        let cookies = self.jar.header();
        let headers = [("User-Agent", self.agent.as_str()), ("Content-Type", "application/x-www-form-urlencoded"), ("Cookie", cookies.as_str())];
        let a = host::request(method, url, &headers, body.map(str::as_bytes), TIMEOUT_MS).map_err(|_| Error::Unreachable("le compte Xiaomi ne répond pas".into()))?;
        self.jar.keep(&a);
        Ok(a)
    }

    /// Follows the redirections by hand (the host does not), keeping the cookies of each hop:
    /// the last answer.
    fn follow(&mut self, url: &str) -> Result<host::Answer> {
        let mut url = url.to_string();
        for _ in 0..5 {
            let a = self.call("GET", &url, None)?;
            match header(&a, "location").filter(|_| (300..400).contains(&a.status)) {
                Some(next) if next.starts_with("https://") => url = next.to_string(),
                Some(next) if next.starts_with('/') => url = format!("{ACCOUNT}{next}"),
                _ => return Ok(a),
            }
        }
        Err(Error::Unreachable("le compte Xiaomi redirige sans fin".into()))
    }
}

/// What a signed-in account gives to call the API.
#[derive(Debug, Clone, PartialEq)]
pub struct Signed {
    pub user_id: String,
    pub ssecurity: String,
    pub service_token: String,
}

/// Signs in; `code`: the one Xiaomi sent by e-mail, when it asks for it.
pub fn sign_in(email: &str, password_md5: &str, code: Option<&str>) -> Result<Signed> {
    let mut s = Session::new(email);
    s.jar.set("userId", email);
    let first = s.call("GET", &format!("{ACCOUNT}/pass/serviceLogin?sid=xiaomiio&_json=true"), None)?;
    let first = account_json(&first.body);
    let sign = first["_sign"].as_str().unwrap_or_default().to_string();
    let fields = [
        ("sid", "xiaomiio"),
        ("hash", password_md5),
        ("callback", "https://sts.api.io.mi.com/sts"),
        ("qs", "%3Fsid%3Dxiaomiio%26_json%3Dtrue"),
        ("user", email),
        ("_sign", sign.as_str()),
        ("_json", "true"),
    ];
    let a = s.call("POST", &format!("{ACCOUNT}/pass/serviceLoginAuth2?{}", query(&fields)), None)?;
    if a.status != 200 {
        return Err(Error::Unreachable(format!("Xiaomi : HTTP {}", a.status)));
    }
    let v = account_json(&a.body);
    if v["captchaUrl"].as_str().is_some_and(|c| !c.is_empty()) {
        return Err(Error::Invalid("Xiaomi demande de résoudre une image (captcha) : connectez-vous une fois à l'appli Mi Home sur ce réseau, puis réessayez plus tard".into()));
    }
    let (ssecurity, location) = match (v["ssecurity"].as_str().filter(|s| s.len() > 4), v["notificationUrl"].as_str().filter(|u| !u.is_empty())) {
        (Some(sec), _) => (sec.to_string(), v["location"].as_str().unwrap_or_default().to_string()),
        (None, Some(notification)) => second_factor(&mut s, notification, code.map(str::trim).filter(|c| !c.is_empty()))?,
        _ => return Err(Error::Invalid("Xiaomi refuse l'e-mail (ou le numéro) ou le mot de passe".into())),
    };
    if s.jar.get("serviceToken").is_none() && !location.is_empty() {
        s.follow(&location)?;
    }
    let service_token = s.jar.get("serviceToken").map(str::to_string).ok_or_else(|| Error::Unreachable("Xiaomi ne donne pas de jeton de service".into()))?;
    let user_id =
        v["userId"].as_i64().map(|u| u.to_string()).or_else(|| v["userId"].as_str().map(str::to_string)).or_else(|| s.jar.get("userId").map(str::to_string)).unwrap_or_default();
    Ok(Signed { user_id, ssecurity, service_token })
}

/// The second factor by e-mail: without the code, asks Xiaomi to send it; with it, verifies it
/// and follows the chain to `ssecurity` and the address that gives the service token.
fn second_factor(s: &mut Session, notification: &str, code: Option<&str>) -> Result<(String, String)> {
    s.follow(notification)?;
    let context = notification.split(['?', '&']).find_map(|p| p.strip_prefix("context=")).unwrap_or_default().to_string();
    s.call("GET", &format!("{ACCOUNT}/identity/list?{}", query(&[("sid", "xiaomiio"), ("context", &context), ("_locale", "en_US")])), None)?;
    let ick = s.jar.get("ick").unwrap_or_default().to_string();
    let Some(code) = code else {
        let params = query(&[("_dc", &(host::now() * 1000).to_string()), ("sid", "xiaomiio"), ("context", &context), ("mask", "0"), ("_locale", "en_US")]);
        let body = query(&[("retry", "0"), ("icode", ""), ("_json", "true"), ("ick", &ick)]);
        s.call("POST", &format!("{ACCOUNT}/identity/auth/sendEmailTicket?{params}"), Some(&body))?;
        return Err(Error::Invalid("Xiaomi a envoyé un code par e-mail : saisissez-le dans « Code », puis connectez à nouveau".into()));
    };
    let params = query(&[("_flag", "8"), ("_json", "true"), ("sid", "xiaomiio"), ("context", &context), ("mask", "0"), ("_locale", "en_US")]);
    let body = query(&[("_flag", "8"), ("ticket", code), ("trust", "true"), ("_json", "true"), ("ick", &ick)]);
    let a = s.call("POST", &format!("{ACCOUNT}/identity/auth/verifyEmail?{params}"), Some(&body))?;
    let v = account_json(&a.body);
    if a.status != 200 || v["code"].as_i64().is_some_and(|c| c != 0) {
        return Err(Error::Invalid("le code de Xiaomi est refusé : videz « Code » pour en recevoir un nouveau".into()));
    }
    let finish = v["location"]
        .as_str()
        .map(str::to_string)
        .or_else(|| header(&a, "location").map(str::to_string))
        .unwrap_or_else(|| format!("{ACCOUNT}/identity/result/check?{}", query(&[("sid", "xiaomiio"), ("context", &context), ("_locale", "en_US")])));
    // result/check sends to serviceLoginAuth2/end, which gives ssecurity in a header, then to the STS.
    let mut url = finish;
    for _ in 0..4 {
        let a = s.call("GET", &url, None)?;
        let pragma = header(&a, "extension-pragma").and_then(|p| breezone_module_sdk::serde_json::from_str::<Value>(p).ok());
        let next = header(&a, "location").map(str::to_string);
        if let Some(sec) = pragma.as_ref().and_then(|p| p["ssecurity"].as_str()).filter(|s| !s.is_empty()) {
            return Ok((sec.to_string(), next.unwrap_or_default()));
        }
        match next {
            Some(n) if n.starts_with("https://") => url = n,
            Some(n) if n.starts_with('/') => url = format!("{ACCOUNT}{n}"),
            // A page of tips before the redirection: asked again.
            _ if a.status == 200 => continue,
            _ => break,
        }
    }
    Err(Error::Unreachable("Xiaomi ne termine pas la double authentification".into()))
}

pub fn api_url(server: &str) -> String {
    match server {
        "cn" => "https://api.io.mi.com/app".into(),
        s => format!("https://{s}.api.io.mi.com/app"),
    }
}

/// An encrypted call of the API: its `result`.
pub fn api(signed: &Signed, server: &str, path: &str, data: &Value) -> Result<Value> {
    let nonce = nonce();
    let key = signed_nonce(&signed.ssecurity, &nonce);
    let key_bytes = b64d(&key);
    #[cfg(test)]
    tests::KEY.with(|k| *k.borrow_mut() = key_bytes.clone());
    let mut params = vec![("data".to_string(), data.to_string())];
    params.push(("rc4_hash__".into(), signature(path, &params, &key)));
    let mut params: Vec<(String, String)> = params.into_iter().map(|(k, v)| (k, STANDARD.encode(rc4(&key_bytes, v.as_bytes())))).collect();
    params.push(("signature".into(), signature(path, &params, &key)));
    params.push(("ssecurity".into(), signed.ssecurity.clone()));
    params.push(("_nonce".into(), nonce));
    let q = params.iter().map(|(k, v)| format!("{k}={}", url_encode(v))).collect::<Vec<_>>().join("&");
    let cookies = format!("userId={}; yetAnotherServiceToken={t}; serviceToken={t}; locale=en_GB; channel=MI_APP_STORE", signed.user_id, t = signed.service_token);
    let headers = [
        ("Accept-Encoding", "identity"),
        ("User-Agent", "Android-7.1.1-1.0.0-ONEPLUS A3010-136-BREEZONE APP/xiaomi.smarthome APPV/62830"),
        ("Content-Type", "application/x-www-form-urlencoded"),
        ("x-xiaomi-protocal-flag-cli", "PROTOCAL-HTTP2"),
        ("MIOT-ENCRYPT-ALGORITHM", "ENCRYPT-RC4"),
        ("Cookie", cookies.as_str()),
    ];
    let a = host::request("POST", &format!("{}{path}?{q}", api_url(server)), &headers, None, TIMEOUT_MS)
        .map_err(|_| Error::Unreachable(format!("le serveur Xiaomi « {server} » ne répond pas")))?;
    if a.status == 401 {
        return Err(Error::Invalid("Xiaomi refuse le jeton de service : connectez à nouveau le compte".into()));
    }
    if a.status != 200 {
        return Err(Error::Unreachable(format!("Xiaomi {path} : HTTP {}", a.status)));
    }
    let clear = rc4(&key_bytes, &b64d(String::from_utf8_lossy(&a.body).trim()));
    let v: Value = breezone_module_sdk::serde_json::from_slice(&clear).map_err(|_| Error::Unreachable(format!("Xiaomi {path} : une réponse illisible")))?;
    if v["code"].as_i64().unwrap_or(0) != 0 {
        return Err(Error::Unreachable(format!("Xiaomi {path} : erreur {} ({})", v["code"], v["message"].as_str().unwrap_or_default())));
    }
    Ok(v["result"].clone())
}

/// The devices of the account on a server, by id: what the `xiaomi` module needs to drive them.
pub fn devices(signed: &Signed, server: &str) -> Result<Map<String, Value>> {
    let homes = api(signed, server, "/v2/homeroom/gethome", &json!({"fg": true, "fetch_share": true, "fetch_share_dev": true, "limit": 300, "app_ver": 7}))?;
    let mut all: Vec<(Value, Value)> = homes["homelist"].as_array().into_iter().flatten().map(|h| (h["id"].clone(), json!(signed.user_id.parse::<i64>().unwrap_or(0)))).collect();
    // The homes shared with this account.
    if let Ok(count) = api(signed, server, "/v2/user/get_device_cnt", &json!({"fetch_own": true, "fetch_share": true})) {
        all.extend(count["share"]["share_family"].as_array().into_iter().flatten().map(|h| (h["home_id"].clone(), h["home_owner"].clone())));
    }
    let mut out = Map::new();
    for (home, owner) in all {
        let home_id = home.as_i64().or_else(|| home.as_str().and_then(|h| h.parse().ok())).unwrap_or(0);
        let list = api(
            signed,
            server,
            "/v2/home/home_device_list",
            &json!({"home_owner": owner, "home_id": home_id, "limit": 200, "get_split_device": true, "support_smart_home": true}),
        )?;
        for d in list["device_info"].as_array().into_iter().flatten() {
            let Some(did) = d["did"].as_str().filter(|d| !d.is_empty()) else { continue };
            let text = |k: &str| d[k].as_str().filter(|v| !v.is_empty()).map(|v| json!(v)).unwrap_or(Value::Null);
            out.insert(
                did.to_string(),
                json!({
                    "name": text("name"),
                    "model": text("model"),
                    "token": text("token"),
                    "ip": text("localip"),
                    "mac": text("mac"),
                    "spec_type": text("spec_type"),
                    "server": server,
                }),
            );
        }
    }
    Ok(out)
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("xiaomi_cloud")?;
        let email = a["email"].as_str().map(str::trim).filter(|e| !e.is_empty()).ok_or_else(|| Error::Invalid("l'identifiant du compte Xiaomi est requis".into()))?;
        // The password is kept only as the hash Xiaomi asks for.
        let hash = match a["password"].as_str().filter(|p| !p.is_empty()) {
            Some(p) => md5_hex(p.as_bytes()).to_uppercase(),
            None => a["password_md5"].as_str().map(str::to_string).ok_or_else(|| Error::Invalid("le mot de passe est requis".into()))?,
        };
        let signed = sign_in(email, &hash, a["code"].as_str())?;
        let chosen = a["server"].as_str().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
        let servers: Vec<String> = match &chosen {
            Some(s) if SERVERS.contains(&s.as_str()) => vec![s.clone()],
            Some(s) => return Err(Error::Invalid(format!("serveur Xiaomi inconnu « {s} » : l'un de {}", SERVERS.join(", ")))),
            None => SERVERS.iter().map(|s| s.to_string()).collect(),
        };
        let mut found = Map::new();
        let mut reached = false;
        for server in &servers {
            match devices(&signed, server) {
                Ok(list) => {
                    reached = true;
                    found.extend(list);
                }
                Err(e @ Error::Invalid(_)) => return Err(e),
                Err(e) => host::log("info", &format!("{server}: {e:?}")),
            }
        }
        if !reached {
            return Err(Error::Unreachable("aucun serveur Xiaomi ne donne la liste des appareils".into()));
        }
        let names: Vec<Value> = found.values().filter_map(|d| d["name"].as_str().map(|n| json!(n))).collect();
        host::account_update(&json!({
            "password": null,
            "code": null,
            "password_md5": hash,
            "user_id": signed.user_id,
            "devices": found,
            "shown": {"devices": names},
        }))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(service: Account);

#[cfg(test)]
mod tests;
