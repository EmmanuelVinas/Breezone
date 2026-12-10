//! eWeLink's open API (version 2), with the application the user declares on eWeLink's developer
//! platform (dev.ewelink.cc): its App ID and App Secret sign the login; the access it gives (30
//! days) is kept in the store. What it is asked: the list of the devices, with their keys and their
//! state, and the orders for the devices not heard on the local network.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::{host, serde_json, Error, Result, Value};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::Sha256;

const TIMEOUT_MS: u32 = 10_000;
/// The region asked first when the form gives none: eWeLink says which is the account's.
const FIRST_REGION: &str = "eu";

pub fn api(region: &str) -> String {
    match region {
        "cn" => "https://cn-apia.coolkit.cn".into(),
        r => format!("https://{r}-apia.coolkit.cc"),
    }
}

/// A region of eWeLink, from the form (empty: found at the login).
pub fn region(text: &str) -> Result<Option<String>> {
    match text.trim().to_ascii_lowercase().as_str() {
        "" => Ok(None),
        r @ ("eu" | "us" | "as" | "cn") => Ok(Some(r.to_string())),
        _ => Err(Error::Invalid("unknown region: eu, us, as or cn".into())),
    }
}

/// HMAC-SHA256 of `message` with the App Secret, in Base64.
pub fn sign(secret: &str, message: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key");
    mac.update(message);
    STANDARD.encode(mac.finalize().into_bytes())
}

pub struct Cloud {
    pub app_id: String,
    pub app_secret: String,
    /// An e-mail address, or a phone number (`+33…`).
    pub account: String,
    pub password: String,
    /// The country code of the account (`+33`).
    pub country: String,
    pub region: Option<String>,
}

/// What eWeLink answers: its data, or its error, message and data.
type Answer = std::result::Result<Value, (i64, String, Value)>;

fn nonce() -> String {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    b.iter().map(|x| ALPHABET[*x as usize % ALPHABET.len()] as char).collect()
}

impl Cloud {
    fn key(&self) -> String {
        format!("access:{}:{}", self.app_id, self.account.to_ascii_lowercase())
    }

    /// The access kept, with its region: (access token, region).
    fn kept(&self) -> Option<(String, String)> {
        let v: Value = serde_json::from_slice(&host::store_get(&self.key())?).ok()?;
        if v["until"].as_i64().is_some_and(|u| u < host::now() + 3600) {
            return None;
        }
        Some((v["at"].as_str()?.to_string(), v["region"].as_str()?.to_string()))
    }

    fn send(&self, method: &str, url: &str, authorization: &str, body: Option<&[u8]>) -> Result<Answer> {
        let nonce = nonce();
        let mut headers = vec![("X-CK-Appid", self.app_id.as_str()), ("X-CK-Nonce", nonce.as_str()), ("Authorization", authorization)];
        if body.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        let answer = host::request(method, url, &headers, body, TIMEOUT_MS)?;
        let v = answer.json()?;
        match v["error"].as_i64() {
            Some(0) => Ok(Ok(v["data"].clone())),
            Some(code) => Ok(Err((code, v["msg"].as_str().unwrap_or_default().to_string(), v["data"].clone()))),
            None => Err(Error::Invalid(format!("eWeLink answers {}", answer.status))),
        }
    }

    /// Logs in (in the account's region, which eWeLink gives when another is asked) and keeps the
    /// access.
    fn login(&self) -> Result<(String, String)> {
        let field = if self.account.starts_with('+') { "phoneNumber" } else { "email" };
        let body = json!({"countryCode": self.country, field: self.account, "password": self.password}).to_string();
        let authorization = format!("Sign {}", sign(&self.app_secret, body.as_bytes()));
        let mut region = self.region.clone().unwrap_or_else(|| FIRST_REGION.to_string());
        for _ in 0..2 {
            match self.send("POST", &format!("{}/v2/user/login", api(&region)), &authorization, Some(body.as_bytes()))? {
                Ok(data) => {
                    let at = data["at"].as_str().ok_or_else(|| Error::Invalid("no access in eWeLink's answer".into()))?.to_string();
                    let region = data["region"].as_str().map(str::to_string).unwrap_or(region);
                    // 30 days: a new login a day before.
                    let until = host::now() + 29 * 86_400;
                    host::store_set(&self.key(), Some(json!({"at": at, "region": region, "until": until}).to_string().as_bytes()));
                    return Ok((at, region));
                }
                // The account is in another region: eWeLink says which.
                Err((10004, _, data)) => match data["region"].as_str() {
                    Some(other) if other != region && matches!(other, "eu" | "us" | "as" | "cn") => region = other.to_string(),
                    _ => break,
                },
                Err((401 | 406, ..)) => return Err(Error::Invalid("eWeLink refuses the signature: check the App ID and the App Secret".into())),
                Err(e) => return Err(refusal(e)),
            }
        }
        Err(Error::Invalid("eWeLink does not say the region of the account".into()))
    }

    /// A request of the API with the access, logged in again once if eWeLink no longer takes it.
    pub fn request(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let body = body.map(Value::to_string);
        let (at, region) = match self.kept() {
            Some(k) => k,
            None => self.login()?,
        };
        let call = |at: &str, region: &str| self.send(method, &format!("{}{path}", api(region)), &format!("Bearer {at}"), body.as_deref().map(str::as_bytes));
        match call(&at, &region)? {
            Err((401 | 402 | 406, ..)) => {
                host::store_set(&self.key(), None);
                let (at, region) = self.login()?;
                call(&at, &region)?.map_err(refusal)
            }
            other => other.map_err(refusal),
        }
    }

    /// The devices of the account (and those shared with it), each `itemData` of eWeLink.
    pub fn devices(&self) -> Result<Vec<Value>> {
        let v = self.request("GET", "/v2/device/thing?num=0", None)?;
        Ok(v["thingList"]
            .as_array()
            .into_iter()
            .flatten()
            // 1: its own, 2: shared with it; 3 is a group.
            .filter(|t| matches!(t["itemType"].as_i64(), Some(1 | 2)))
            .map(|t| t["itemData"].clone())
            .filter(|d| d["deviceid"].is_string())
            .collect())
    }

    /// An order through the cloud.
    pub fn control(&self, id: &str, params: &Value) -> Result<()> {
        self.request("POST", "/v2/device/thing/status", Some(&json!({"type": 1, "id": id, "params": params}))).map(|_| ())
    }
}

fn refusal((code, msg, _): (i64, String, Value)) -> Error {
    Error::Invalid(match code {
        400 if msg.to_ascii_lowercase().contains("sign") => "eWeLink refuses the signature: check the App Secret".into(),
        401 | 402 => "eWeLink refuses the access: log in again".into(),
        407 => "eWeLink refuses this App ID (or it may not log in with a password)".into(),
        10001 | 10014 => "eWeLink refuses the e-mail address, the phone number or the password".into(),
        10003 => "eWeLink does not know this account".into(),
        30022 => "the device is offline for eWeLink".into(),
        _ => format!("eWeLink {code}: {msg}"),
    })
}
