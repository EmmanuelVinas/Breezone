//! LG's ThinQ Connect API: a personal access token (connect-pat.lgthinq.com), the country of the
//! account, and LG's public API key; every answer is `{"response": …}` or `{"error": {code, message}}`.

use breezone_module_sdk::{host, serde_json, Error, Result, Value};
use sha2::{Digest, Sha256};
use std::cell::Cell;

/// The public key of the ThinQ Connect API (the same for every client).
const API_KEY: &str = "v6GFvkweNo7DK7yD3ylIZ9w52aKBU0eJ7wLXkSR3";
const TIMEOUT_MS: u32 = 15_000;

/// The countries of LG's American and Asian servers; the others are on the European one.
const AMERICA: &[&str] = &[
    "AG", "AR", "AW", "BB", "BO", "BR", "BS", "BZ", "CA", "CL", "CO", "CR", "CU", "DM", "DO", "EC", "GD", "GT", "GY", "HN", "HT", "JM", "KN", "LC", "MX", "NI", "PA", "PE", "PR",
    "PY", "SR", "SV", "TT", "US", "UY", "VC", "VE",
];
const ASIA: &[&str] = &["AU", "BD", "CN", "HK", "ID", "IN", "JP", "KH", "KR", "LA", "LK", "MM", "MY", "NP", "NZ", "PH", "SG", "TH", "TW", "VN"];

pub fn base(country: &str) -> String {
    let region = if AMERICA.contains(&country) {
        "aic"
    } else if ASIA.contains(&country) {
        "kic"
    } else {
        "eic"
    };
    format!("https://api-{region}.lgthinq.com")
}

pub struct Api {
    pub base: String,
    pub token: String,
    pub country: String,
    /// What tells this client apart for LG: drawn from the token, so it stays the same.
    pub client: String,
    pub sent: Cell<u64>,
}

impl Api {
    pub fn new(base: String, token: String, country: String) -> Api {
        let client = format!("breezone-{}", &hex(&Sha256::digest(token.as_bytes()))[..32]);
        Api { base, token, country, client, sent: Cell::new(0) }
    }

    /// A new message id: 16 bytes in URL-safe base64, as LG asks.
    fn message_id(&self) -> String {
        self.sent.set(self.sent.get() + 1);
        let seed = format!("{}:{}:{}", self.client, host::now(), self.sent.get());
        base64url(&Sha256::digest(seed.as_bytes())[..16])
    }

    pub fn request(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let id = self.message_id();
        let auth = format!("Bearer {}", self.token);
        let mut headers = vec![
            ("Authorization", auth.as_str()),
            ("x-country", self.country.as_str()),
            ("x-message-id", id.as_str()),
            ("x-client-id", self.client.as_str()),
            ("x-api-key", API_KEY),
            ("x-service-phase", "OP"),
            ("Content-Type", "application/json"),
        ];
        if method == "POST" {
            headers.push(("x-conditional-control", "true"));
        }
        let body = body.map(Value::to_string);
        let answer = host::request(method, &format!("{}/{path}", self.base), &headers, body.as_ref().map(String::as_bytes), TIMEOUT_MS)?;
        let v: Value = serde_json::from_slice(&answer.body).unwrap_or(Value::Null);
        if (200..300).contains(&answer.status) {
            return Ok(v.get("response").cloned().unwrap_or(Value::Null));
        }
        let code = v["error"]["code"].as_str().unwrap_or_default().to_string();
        let message = v["error"]["message"].as_str().unwrap_or("no message").to_string();
        Err(refusal(answer.status, &code, &message))
    }
}

/// LG's refusal, told plainly when it is the user's to fix.
pub fn refusal(status: u16, code: &str, message: &str) -> Error {
    match code {
        "1103" | "1218" | "1302" => Error::Invalid("LG refuses the personal access token: create a new one on connect-pat.lgthinq.com".into()),
        "1307" => Error::Invalid("LG does not serve this country: give the country of the ThinQ account (FR, BE, US…)".into()),
        "1306" => Error::Unreachable("LG limits the number of calls: the next reading will try again".into()),
        "1222" => Error::Unreachable("the appliance is not connected to LG".into()),
        _ if status == 401 => Error::Invalid(format!("LG refuses the token ({code}: {message})")),
        _ => Error::Unreachable(format!("LG: {status} {code} {message}")),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Base64 for URLs, without padding.
pub fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}
