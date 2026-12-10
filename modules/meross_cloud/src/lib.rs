//! The Meross account (the one of the Meross app), only for what the devices do not give on the
//! local network: the key that signs their messages, and the names given in the app. As the
//! `meross_lan` integration of Home Assistant (its cloud API):
//!
//!   POST {domain}/v1/Auth/signIn     {timestamp, nonce, params: base64(json), sign}   → {key, token, domain…}
//!   POST {domain}/v1/Device/devList  (Authorization: Basic <token>)                  → [{uuid, devName, channels}]
//!
//! `sign` is md5(SECRET + timestamp + nonce + params), the password is sent as its MD5: only that
//! hash is kept. The `meross` module reads the key and the names, and drives the devices locally.

use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{host, json, module, Error, Map, Result, Service, Value};
use md5::{Digest, Md5};

/// The key of the Meross app, which signs its calls to the cloud.
const SECRET: &str = "23x17ahWarFH6w29";
/// It sends each account to the domain of its region (apiStatus 1030).
const LEGACY: &str = "https://iot.meross.com";

pub fn md5_hex(text: &str) -> String {
    Md5::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn nonce() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("random bytes");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A call to the cloud of Meross: its `data`, or why it was refused.
fn post(url: &str, data: &Value, token: Option<&str>) -> Result<Value> {
    let timestamp = (host::now() * 1000).to_string();
    let nonce = nonce();
    let params = STANDARD.encode(data.to_string());
    let body = json!({"timestamp": timestamp.parse::<i64>().unwrap_or(0), "nonce": nonce, "params": params, "sign": md5_hex(&format!("{SECRET}{timestamp}{nonce}{params}"))});
    let auth = token.map(|t| format!("Basic {t}"));
    let mut headers = vec![("Content-Type", "application/json")];
    if let Some(a) = &auth {
        headers.push(("Authorization", a.as_str()));
    }
    let a = host::request("POST", url, &headers, Some(body.to_string().as_bytes()), 15_000).map_err(|_| Error::Unreachable("le cloud Meross ne répond pas".into()))?;
    if !(200..300).contains(&a.status) {
        return Err(Error::Unreachable(format!("Meross : HTTP {}", a.status)));
    }
    let v: Value = a.json()?;
    match v["apiStatus"].as_i64().unwrap_or(0) {
        0 => Ok(v["data"].clone()),
        1030 => Err(Error::Unsupported(format!("redirect:{}", v["data"]["domain"].as_str().unwrap_or_default()))),
        1002 | 1004 | 1005 | 1008 | 1001 => Err(Error::Invalid("Meross refuse l'e-mail ou le mot de passe".into())),
        1033 => Err(Error::Invalid("Meross demande le code de double authentification : saisissez-le dans « Code », puis connectez à nouveau".into())),
        1032 => Err(Error::Invalid("le code de double authentification est refusé : saisissez le nouveau".into())),
        1003 => Err(Error::Invalid("ce compte Meross est désactivé ou supprimé".into())),
        1028 | 1035 | 1042 => Err(Error::Unreachable("Meross refuse pour l'instant (trop de demandes) : réessayez plus tard".into())),
        s => Err(Error::Unreachable(format!("Meross : erreur {s} ({})", v["info"].as_str().unwrap_or_default()))),
    }
}

/// Signs in (following the account to the domain of its region): `{key, token, domain, userid…}`.
pub fn sign_in(email: &str, password_md5: &str, code: Option<&str>) -> Result<Value> {
    let mut data = json!({"email": email, "password": password_md5, "encryption": 1, "agree": 0});
    if let Some(c) = code.filter(|c| !c.is_empty()) {
        data["mfaCode"] = json!(c);
    }
    let first = post(&format!("{LEGACY}/v1/Auth/signIn"), &data, None);
    let (got, domain) = match first {
        Err(Error::Unsupported(r)) if r.starts_with("redirect:") => {
            let domain = r.trim_start_matches("redirect:").trim_end_matches('/').to_string();
            if !domain.starts_with("https://") {
                return Err(Error::Unreachable("Meross renvoie vers un domaine inattendu".into()));
            }
            (post(&format!("{domain}/v1/Auth/signIn"), &data, None)?, domain)
        }
        other => (other?, LEGACY.to_string()),
    };
    for k in ["key", "token"] {
        if got[k].as_str().is_none_or(str::is_empty) {
            return Err(Error::Unreachable(format!("Meross : « {k} » manque dans la réponse")));
        }
    }
    let mut got = got;
    if got["domain"].as_str().is_none_or(str::is_empty) {
        got["domain"] = json!(domain);
    }
    Ok(got)
}

/// The devices of the account, by uuid: their name, type and the names of their channels.
pub fn devices(domain: &str, token: &str) -> Result<Map<String, Value>> {
    let list = post(&format!("{}/v1/Device/devList", domain.trim_end_matches('/')), &json!({}), Some(token))?;
    Ok(list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let uuid = d["uuid"].as_str()?.to_string();
            let channels: Vec<Value> = d["channels"].as_array().into_iter().flatten().map(|c| json!(c["devName"].as_str().unwrap_or_default())).collect();
            Some((uuid, json!({"name": d["devName"].as_str().unwrap_or_default(), "type": d["deviceType"].as_str().unwrap_or_default(), "channels": channels})))
        })
        .collect())
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("meross_cloud")?;
        let email = a["email"].as_str().map(str::trim).filter(|e| !e.is_empty()).ok_or_else(|| Error::Invalid("l'e-mail du compte Meross est requis".into()))?;
        // The password is kept only as the hash Meross asks for.
        let hash = match a["password"].as_str().filter(|p| !p.is_empty()) {
            Some(p) => md5_hex(p),
            None => a["password_md5"].as_str().map(str::to_string).ok_or_else(|| Error::Invalid("le mot de passe est requis".into()))?,
        };
        let creds = sign_in(email, &hash, a["code"].as_str())?;
        let domain = creds["domain"].as_str().unwrap_or(LEGACY).to_string();
        let token = creds["token"].as_str().unwrap_or_default().to_string();
        // Not every account may list its devices: the devices then go by their type.
        let found = devices(&domain, &token).unwrap_or_else(|e| {
            host::log("info", &format!("devices not listed: {e:?}"));
            Map::new()
        });
        let names: Vec<Value> = found.values().filter_map(|d| d["name"].as_str().filter(|n| !n.is_empty()).map(|n| json!(n))).collect();
        host::account_update(&json!({
            "password": null,
            "code": null,
            "password_md5": hash,
            "key": creds["key"],
            "token": token,
            "domain": domain,
            "userid": creds["userid"],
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
