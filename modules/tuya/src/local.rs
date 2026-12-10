//! Tuya's local protocol, as tinytuya (and Home Assistant's tuya-local through it) speaks it: on
//! TCP port 6668 of the device, frames `00 00 55 AA` (3.3, 3.4) or `00 00 66 99` (3.5), their
//! payload ciphered with the device's local key (3.3), or with a session key both sides work out
//! from it (3.4, 3.5). Devices announce themselves every few seconds on UDP ports 6666 and 6667
//! (7000 for some of 3.5), with a key every Tuya app knows.

use crate::crypto;
use breezone_module_sdk::{serde_json, Value};
use serde_json::json;

/// What every device ciphers its announces with: MD5 of `yGAdlopoPVldABfn`.
pub const UDP_KEY: [u8; 16] = [108, 30, 200, 226, 187, 155, 181, 154, 181, 11, 13, 175, 100, 155, 65, 10];
/// The ports the announces come to.
pub const ANNOUNCE_PORTS: [u16; 3] = [6666, 6667, 7000];
pub const TCP_PORT: u16 = 6668;

const PREFIX_55AA: [u8; 4] = [0, 0, 0x55, 0xAA];
const SUFFIX_55AA: [u8; 4] = [0, 0, 0xAA, 0x55];
const PREFIX_6699: [u8; 4] = [0, 0, 0x66, 0x99];
const SUFFIX_6699: [u8; 4] = [0, 0, 0x99, 0x66];
/// Larger is a stream out of step, not a frame.
const MAX_FRAME: usize = 64 << 10;

pub const NEG_START: u32 = 3;
pub const NEG_RESPONSE: u32 = 4;
pub const NEG_FINISH: u32 = 5;
pub const CONTROL: u32 = 7;
pub const HEART_BEAT: u32 = 9;
pub const DP_QUERY: u32 = 0x0a;
pub const CONTROL_NEW: u32 = 0x0d;
pub const DP_QUERY_NEW: u32 = 0x10;

/// Commands whose payload never carries the version header.
const NO_HEADER: [u32; 7] = [DP_QUERY, DP_QUERY_NEW, 0x12, HEART_BEAT, NEG_START, NEG_RESPONSE, NEG_FINISH];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// 3.2 and 3.3: the local key itself.
    V33,
    /// A session key, ECB and HMAC.
    V34,
    /// A session key, GCM.
    V35,
}

impl Version {
    /// 3.1 (plain JSON, signed with MD5) is left aside: firmwares from before 2019.
    pub fn parse(v: &str) -> Option<Self> {
        match v.trim() {
            "3.2" | "3.3" => Some(Version::V33),
            "3.4" => Some(Version::V34),
            "3.5" => Some(Version::V35),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Version::V33 => "3.3",
            Version::V34 => "3.4",
            Version::V35 => "3.5",
        }
    }

    /// `3.x` and twelve zeros, before the payload of some commands.
    fn header(self) -> Vec<u8> {
        let mut h = self.name().as_bytes().to_vec();
        h.extend([0u8; 12]);
        h
    }

    pub fn negotiates(self) -> bool {
        self != Version::V33
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub seq: u32,
    pub cmd: u32,
    pub payload: Vec<u8>,
}

/// A frame to send. `retcode`: what a device puts before its payload (the bench's devices).
pub fn pack(version: Version, key: &[u8; 16], seq: u32, cmd: u32, payload: &[u8], retcode: Option<u32>, nonce: [u8; 12]) -> Vec<u8> {
    let mut plain = vec![];
    if version != Version::V33 && !NO_HEADER.contains(&cmd) {
        plain.extend(version.header());
    }
    plain.extend_from_slice(payload);
    if version == Version::V35 {
        let mut inner = retcode.map(|r| r.to_be_bytes().to_vec()).unwrap_or_default();
        inner.extend(plain);
        let mut out = PREFIX_6699.to_vec();
        out.extend(0u16.to_be_bytes());
        out.extend(seq.to_be_bytes());
        out.extend(cmd.to_be_bytes());
        out.extend(((inner.len() + 28) as u32).to_be_bytes());
        let (data, tag) = crypto::gcm_encrypt(key, &nonce, &out[4..], &inner);
        out.extend(nonce);
        out.extend(data);
        out.extend(tag);
        out.extend(SUFFIX_6699);
        return out;
    }
    let mut body = retcode.map(|r| r.to_be_bytes().to_vec()).unwrap_or_default();
    let ciphered = crypto::ecb_encrypt(key, &plain);
    if version == Version::V33 && !NO_HEADER.contains(&cmd) {
        body.extend(version.header());
    }
    body.extend(ciphered);
    let trailer = if version == Version::V34 { 36 } else { 8 };
    let mut out = PREFIX_55AA.to_vec();
    out.extend(seq.to_be_bytes());
    out.extend(cmd.to_be_bytes());
    out.extend(((body.len() + trailer) as u32).to_be_bytes());
    out.extend(body);
    if version == Version::V34 {
        let mac = crypto::hmac(key, &out);
        out.extend(mac);
    } else {
        let crc = crypto::crc32(&out);
        out.extend(crc.to_be_bytes());
    }
    out.extend(SUFFIX_55AA);
    out
}

/// The next whole frame of what a stream gave, taken out of `buf` (what comes before a prefix is
/// dropped); `None` until it has all come.
pub fn next_frame(buf: &mut Vec<u8>) -> Option<Vec<u8>> {
    loop {
        let start = buf.windows(4).position(|w| w == PREFIX_55AA || w == PREFIX_6699);
        match start {
            None => {
                let keep = buf.len().saturating_sub(3);
                buf.drain(..keep);
                return None;
            }
            Some(s) => {
                buf.drain(..s);
            }
        }
        let wide = buf[..4] == PREFIX_6699;
        let head = if wide { 18 } else { 16 };
        if buf.len() < head {
            return None;
        }
        let at = if wide { 14 } else { 12 };
        let len = u32::from_be_bytes(buf[at..at + 4].try_into().ok()?) as usize;
        if len > MAX_FRAME {
            buf.drain(..4);
            continue;
        }
        let total = head + len + if wide { 4 } else { 0 };
        if buf.len() < total {
            return None;
        }
        return Some(buf.drain(..total).collect());
    }
}

/// A frame received, checked and deciphered with `key`; `None` when it is not whole or the key is
/// not the one it was made with.
pub fn open(version: Version, key: &[u8; 16], data: &[u8]) -> Option<Frame> {
    if data.get(..4)? == PREFIX_6699 {
        let len = u32::from_be_bytes(data.get(14..18)?.try_into().ok()?) as usize;
        if len < 28 || data.len() < 18 + len {
            return None;
        }
        let nonce: [u8; 12] = data[18..30].try_into().ok()?;
        let plain = crypto::gcm_decrypt(key, &nonce, &data[4..18], &data[30..18 + len - 16], &data[18 + len - 16..18 + len])?;
        // A device puts its return code first (0 or 1), except in some of its announces.
        let plain = if plain.len() >= 4 && plain[..3] == [0, 0, 0] { plain[4..].to_vec() } else { plain };
        let cmd = u32::from_be_bytes(data[10..14].try_into().ok()?);
        let mut payload = strip_header(plain);
        // The zeros some devices pad their JSON with; a negotiation frame is binary (a nonce and an
        // HMAC, which may end with a zero byte) and is kept whole.
        if !matches!(cmd, NEG_START | NEG_RESPONSE | NEG_FINISH) {
            while payload.last() == Some(&0) {
                payload.pop();
            }
        }
        return Some(Frame { seq: u32::from_be_bytes(data[6..10].try_into().ok()?), cmd, payload });
    }
    if data.get(..4)? != PREFIX_55AA {
        return None;
    }
    let len = u32::from_be_bytes(data.get(12..16)?.try_into().ok()?) as usize;
    let trailer = if version == Version::V34 { 36 } else { 8 };
    if len < trailer || data.len() < 16 + len {
        return None;
    }
    let end = 16 + len - trailer;
    let good =
        if version == Version::V34 { crypto::hmac(key, &data[..end])[..] == data[end..end + 32] } else { crypto::crc32(&data[..end]).to_be_bytes()[..] == data[end..end + 4] };
    if !good {
        return None;
    }
    let mut body = &data[16..end];
    // The return code of a device's answer (0 or 1), never the start of a cipher or of a header.
    if body.len() >= 4 && body[..3] == [0, 0, 0] {
        body = &body[4..];
    }
    let payload = match version {
        Version::V34 => strip_header(if body.is_empty() { vec![] } else { crypto::ecb_decrypt(key, body)? }),
        _ => {
            let body = strip_header(body.to_vec());
            if body.is_empty() || body.first() == Some(&b'{') {
                body
            } else {
                crypto::ecb_decrypt(key, &body)?
            }
        }
    };
    Some(Frame { seq: u32::from_be_bytes(data[4..8].try_into().ok()?), cmd: u32::from_be_bytes(data[8..12].try_into().ok()?), payload })
}

/// Without the `3.x` header (of any version: an announce of 3.5 opened as 3.3).
fn strip_header(payload: Vec<u8>) -> Vec<u8> {
    if payload.len() >= 15 && payload[0] == b'3' && payload[1] == b'.' && payload[3..15].iter().all(|b| *b == 0) {
        payload[15..].to_vec()
    } else {
        payload
    }
}

/// What a device announces of itself: its id (that of the cloud), its address, its version.
#[derive(Debug, Clone, PartialEq)]
pub struct Announce {
    pub id: String,
    pub ip: String,
    pub version: String,
}

/// An announce heard on 6666, 6667 or 7000 (`00 00 55 AA` plain or ciphered, or `00 00 66 99`).
pub fn announce(datagram: &[u8]) -> Option<Announce> {
    let frame = open(Version::V33, &UDP_KEY, datagram).or_else(|| open(Version::V35, &UDP_KEY, datagram))?;
    let v: Value = serde_json::from_slice(&frame.payload).ok()?;
    let id = v["gwId"].as_str().or(v["devId"].as_str())?.to_string();
    let ip = v["ip"].as_str()?.to_string();
    ip.parse::<std::net::Ipv4Addr>().ok().filter(|ip| ip.is_private())?;
    Some(Announce { id, ip, version: v["version"].as_str().unwrap_or("3.3").to_string() })
}

/// The negotiation of a session key (3.4, 3.5): the first frame, the device's nonce awaited.
pub fn negotiation_start(version: Version, local_key: &[u8; 16], seq: u32, nonce: &[u8; 16], iv: [u8; 12]) -> Vec<u8> {
    pack(version, local_key, seq, NEG_START, nonce, None, iv)
}

/// From the device's answer (its nonce, and the HMAC of ours that proves it has the same key): the
/// last frame, and the session key. `None` when the device does not have this key.
pub fn negotiation_finish(version: Version, local_key: &[u8; 16], seq: u32, ours: &[u8; 16], answer: &[u8], iv: [u8; 12]) -> Option<(Vec<u8>, [u8; 16])> {
    if answer.len() < 48 || crypto::hmac(local_key, ours)[..] != answer[16..48] {
        return None;
    }
    let theirs: [u8; 16] = answer[..16].try_into().ok()?;
    let finish = pack(version, local_key, seq, NEG_FINISH, &crypto::hmac(local_key, &theirs), None, iv);
    let mut mixed = [0u8; 16];
    for i in 0..16 {
        mixed[i] = ours[i] ^ theirs[i];
    }
    let session = match version {
        Version::V35 => {
            let nonce: [u8; 12] = ours[..12].try_into().ok()?;
            crypto::gcm_encrypt(local_key, &nonce, &[], &mixed).0.try_into().ok()?
        }
        _ => crypto::encrypt_block(local_key, mixed),
    };
    Some((finish, session))
}

/// The question of a device's data points: `device22`, those of 3.3 that want them listed.
pub fn query(version: Version, id: &str, t: i64, device22: Option<&[String]>) -> (u32, Vec<u8>) {
    match (version, device22) {
        (Version::V33, Some(dps)) => {
            let dps: serde_json::Map<String, Value> = dps.iter().map(|d| (d.clone(), Value::Null)).collect();
            (CONTROL_NEW, json!({"devId": id, "uid": id, "t": t.to_string(), "dps": dps}).to_string().into_bytes())
        }
        (Version::V33, None) => (DP_QUERY, json!({"gwId": id, "devId": id, "uid": id, "t": t.to_string()}).to_string().into_bytes()),
        _ => (DP_QUERY_NEW, b"{}".to_vec()),
    }
}

/// An order: data points and their values.
pub fn control(version: Version, id: &str, t: i64, dps: &serde_json::Map<String, Value>) -> (u32, Vec<u8>) {
    match version {
        Version::V33 => (CONTROL, json!({"devId": id, "uid": id, "t": t.to_string(), "dps": dps}).to_string().into_bytes()),
        _ => (CONTROL_NEW, json!({"protocol": 5, "t": t, "data": {"dps": dps}}).to_string().into_bytes()),
    }
}

pub fn heart_beat(id: &str) -> (u32, Vec<u8>) {
    (HEART_BEAT, json!({"gwId": id, "devId": id}).to_string().into_bytes())
}

/// What a frame says of the data points (`dps`, or `data.dps`): `Err` when the device wants them
/// listed in the question (`data unvalid`).
pub fn dps(payload: &[u8]) -> Result<Option<serde_json::Map<String, Value>>, ()> {
    if payload.windows(12).any(|w| w == b"data unvalid") {
        return Err(());
    }
    let Ok(v) = serde_json::from_slice::<Value>(payload) else { return Ok(None) };
    Ok(v["dps"].as_object().or_else(|| v["data"]["dps"].as_object()).cloned())
}

/// A colour as the device keeps it (`HHHHSSSSVVVV` in hexadecimal, or `RRGGBBHHHHSSVV` for the
/// first `colour_data`), as the cloud gives it (`{"h", "s", "v"}`).
pub fn colour_from_hex(hex: &str) -> Option<Value> {
    let n = |a: usize, b: usize| u32::from_str_radix(hex.get(a..b)?, 16).ok();
    match hex.len() {
        12 => Some(json!({"h": n(0, 4)?, "s": n(4, 8)?, "v": n(8, 12)?})),
        14 => Some(json!({"h": n(6, 10)?, "s": n(10, 12)?, "v": n(12, 14)?})),
        _ => None,
    }
}

/// The other way: `v2` the 12 digits of `colour_data_v2`, else the 14 of `colour_data`.
pub fn colour_to_hex(c: &Value, v2: bool) -> Option<String> {
    let c = match c {
        Value::String(s) => serde_json::from_str(s).ok()?,
        o => o.clone(),
    };
    let (h, s, v) = (c["h"].as_f64()?, c["s"].as_f64()?, c["v"].as_f64()?);
    if v2 {
        return Some(format!("{:04x}{:04x}{:04x}", h as u32, s as u32, v as u32));
    }
    // RGB first, from the hue and the saturation and value out of 255.
    let (s1, v1) = (s / 255.0, v / 255.0);
    let ch = v1 * s1;
    let x = ch * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h as u32 % 360) / 60 {
        0 => (ch, x, 0.0),
        1 => (x, ch, 0.0),
        2 => (0.0, ch, x),
        3 => (0.0, x, ch),
        4 => (x, 0.0, ch),
        _ => (ch, 0.0, x),
    };
    let m = v1 - ch;
    let byte = |n: f64| ((n + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Some(format!("{:02x}{:02x}{:02x}{:04x}{:02x}{:02x}", byte(r), byte(g), byte(b), h as u32, s as u32, v as u32))
}
