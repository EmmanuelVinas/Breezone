//! Tuya's open API: each request signed with HMAC-SHA256 of the project's secret, with a token
//! of two hours that the store keeps.

use breezone_module_sdk::{host, serde_json, Error, Result, Value};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::{Digest, Sha256};

const TIMEOUT_MS: u32 = 10_000;

/// The data centers, by their short name (that of Tuya's developer platform).
pub fn base(region: &str) -> Result<String> {
    let host = match region.trim().to_ascii_lowercase().as_str() {
        "" | "eu" | "europe" => "openapi.tuyaeu.com",
        "weu" | "eu-west" => "openapi-weaz.tuyaeu.com",
        "us" | "america" => "openapi.tuyaus.com",
        "ueaz" | "us-east" => "openapi-ueaz.tuyaus.com",
        "cn" | "china" => "openapi.tuyacn.com",
        "in" | "india" => "openapi.tuyain.com",
        _ => return Err(Error::Invalid("unknown data center: eu, weu, us, ueaz, cn or in".into())),
    };
    Ok(format!("https://{host}"))
}

pub struct Cloud {
    pub base: String,
    pub id: String,
    pub secret: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Cloud {
    /// `client_id + access_token + t + METHOD\nsha256(body)\n\npath`, its HMAC in capitals.
    pub fn sign(&self, method: &str, path: &str, body: &[u8], token: &str, t: &str) -> String {
        let text = format!("{}{token}{t}{method}\n{}\n\n{path}", self.id, hex(&Sha256::digest(body)));
        let mut mac = Hmac::<Sha256>::new_from_slice(self.secret.as_bytes()).expect("any key");
        mac.update(text.as_bytes());
        hex(&mac.finalize().into_bytes()).to_ascii_uppercase()
    }

    fn token_key(&self) -> String {
        format!("token:{}", self.id)
    }

    fn token(&self) -> Result<String> {
        let now = host::now();
        if let Some(kept) = host::store_get(&self.token_key()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            if kept["until"].as_i64().is_some_and(|u| u > now + 60) {
                if let Some(t) = kept["token"].as_str() {
                    return Ok(t.to_string());
                }
            }
        }
        let v = self.call("GET", "/v1.0/token?grant_type=1", None, "")?.map_err(refusal)?;
        let token = v["access_token"].as_str().ok_or_else(|| Error::Invalid("no token in Tuya's answer".into()))?.to_string();
        let until = now + v["expire_time"].as_i64().unwrap_or(7200);
        host::store_set(&self.token_key(), Some(json!({"token": token, "until": until}).to_string().as_bytes()));
        Ok(token)
    }

    /// The result, or Tuya's code and message when it refuses.
    fn call(&self, method: &str, path: &str, body: Option<&Value>, token: &str) -> Result<std::result::Result<Value, (i64, String)>> {
        let body = body.map(Value::to_string).unwrap_or_default();
        let t = (host::now() * 1000).to_string();
        let sign = self.sign(method, path, body.as_bytes(), token, &t);
        let mut headers = vec![("client_id", self.id.as_str()), ("sign", sign.as_str()), ("t", t.as_str()), ("sign_method", "HMAC-SHA256")];
        if !token.is_empty() {
            headers.push(("access_token", token));
        }
        if method != "GET" {
            headers.push(("Content-Type", "application/json"));
        }
        let answer = host::request(method, &format!("{}{path}", self.base), &headers, (method != "GET").then_some(body.as_bytes()), TIMEOUT_MS)?;
        let v = answer.json()?;
        if v["success"].as_bool() == Some(true) {
            return Ok(Ok(v["result"].clone()));
        }
        Ok(Err((v["code"].as_i64().unwrap_or_default(), v["msg"].as_str().unwrap_or("refused").to_string())))
    }

    /// A request of the API, with the token renewed once if Tuya says it is no longer valid.
    pub fn request(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let token = self.token()?;
        match self.call(method, path, body, &token)? {
            Err((1010..=1012, _)) => {
                host::store_set(&self.token_key(), None);
                let token = self.token()?;
                self.call(method, path, body, &token)?.map_err(refusal)
            }
            other => other.map_err(refusal),
        }
    }
}

fn refusal((code, msg): (i64, String)) -> Error {
    Error::Invalid(match code {
        1004 => "Tuya refuses the signature: check the Access Secret".into(),
        2009 => "Tuya does not know this Access ID".into(),
        1106 => "Tuya refuses: check the UID of the app account linked to the project".into(),
        28841105 | 28841107 => "this project is not in this data center".into(),
        _ => format!("Tuya {code}: {msg}"),
    })
}
