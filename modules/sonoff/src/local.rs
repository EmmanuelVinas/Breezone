//! The local network of eWeLink (as Home Assistant's SonoffLAN): each device announces itself by
//! mDNS (`_ewelink._tcp`), its state in the TXT of its announce (`data1` to `data4`), again at each
//! change; it takes its orders in HTTP (`POST /zeroconf/<command>`, port 8081). Both ciphered with
//! AES-128-CBC, the key md5 of the device's key the cloud gives (`devicekey`), unless it is in DIY
//! mode.

use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::host::Announced;
use breezone_module_sdk::{serde_json, Value};
use md5::{Digest, Md5};
use serde_json::{json, Map};

pub const SERVICE: &str = "_ewelink._tcp";
pub const PORT: u16 = 8081;

/// The key of the exchanges with a device: md5 of its `devicekey`.
pub fn key(devicekey: &str) -> [u8; 16] {
    Md5::digest(devicekey.as_bytes()).into()
}

pub fn encrypt(key: &[u8; 16], iv: &[u8; 16], plain: &[u8]) -> Vec<u8> {
    let mut buf = plain.to_vec();
    buf.resize(plain.len() + 16, 0);
    cbc::Encryptor::<aes::Aes128>::new(key.into(), iv.into()).encrypt_padded::<cbc::cipher::block_padding::Pkcs7>(&mut buf, plain.len()).map(|c| c.to_vec()).unwrap_or_default()
}

pub fn decrypt(key: &[u8; 16], iv: &[u8; 16], cipher: &[u8]) -> Option<Vec<u8>> {
    let mut buf = cipher.to_vec();
    cbc::Decryptor::<aes::Aes128>::new(key.into(), iv.into()).decrypt_padded::<cbc::cipher::block_padding::Pkcs7>(&mut buf).ok().map(|p| p.to_vec())
}

/// Parameters ciphered in Base64 (`data`, `iv`), as JSON.
pub fn open(key: &[u8; 16], data: &str, iv: &str) -> Option<Map<String, Value>> {
    let iv: [u8; 16] = STANDARD.decode(iv.trim()).ok()?.try_into().ok()?;
    let plain = decrypt(key, &iv, &STANDARD.decode(data.trim()).ok()?)?;
    parameters(&plain)
}

fn parameters(text: &[u8]) -> Option<Map<String, Value>> {
    // Some firmwares end their JSON with padding of their own.
    let end = text.iter().rposition(|b| *b == b'}')?;
    match serde_json::from_slice(&text[..=end]).ok()? {
        Value::Object(m) => Some(m),
        _ => None,
    }
}

/// What an announce says of a device.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub id: String,
    pub ip: String,
    pub port: u16,
    /// Its counter of changes.
    pub seq: Option<i64>,
    /// Its parameters: `None` when they could not be read (ciphered with another key).
    pub params: Option<Map<String, Value>>,
}

/// An announce of `_ewelink._tcp`: its device and state, read with `key` when ciphered. `None`
/// for what is not a device of eWeLink (its bridges of Zigbee announce themselves too).
pub fn heard(a: &Announced, key: impl Fn(&str) -> Option<[u8; 16]>) -> Option<Heard> {
    if !a.name.to_ascii_lowercase().starts_with("ewelink") {
        return None;
    }
    let id = a.txt.get("id").cloned().or_else(|| a.name.get(8..18).map(str::to_ascii_lowercase))?;
    let data: String = (1..=4).filter_map(|i| a.txt.get(&format!("data{i}"))).map(String::as_str).collect();
    let params = if data.is_empty() {
        None
    } else if a.txt.get("encrypt").map(String::as_str) == Some("true") {
        key(&id).and_then(|k| open(&k, &data, a.txt.get("iv")?))
    } else {
        parameters(data.as_bytes())
    };
    Some(Heard { id, ip: a.ip.to_string(), port: if a.port == 0 { PORT } else { a.port }, seq: a.txt.get("seq").and_then(|s| s.parse().ok()), params })
}

/// The command of an order: the name of its first parameter (`switch`, `switches`), as the
/// devices take it.
pub fn command(params: &Map<String, Value>) -> String {
    if params.contains_key("brightness") {
        return "dimmable".into();
    }
    params.keys().next().cloned().unwrap_or_else(|| "getState".into())
}

/// The body of an order to a device, ciphered with its key (in DIY mode, without).
pub fn order(id: &str, sequence: &str, params: &Map<String, Value>, key: Option<&[u8; 16]>, iv: [u8; 16]) -> Value {
    let data = Value::Object(params.clone());
    match key {
        Some(k) => json!({
            "sequence": sequence,
            "deviceid": id,
            "selfApikey": "123",
            "encrypt": true,
            "iv": STANDARD.encode(iv),
            "data": STANDARD.encode(encrypt(k, &iv, data.to_string().as_bytes())),
        }),
        None => json!({"sequence": sequence, "deviceid": id, "selfApikey": "123", "data": data}),
    }
}
