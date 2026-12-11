//! The local protocol of Roborock robots (TCP 58867) and their announces (UDP 58866).
//!
//! A frame: its length (4 bytes), then `version` (`1.0` or `L01`), `seq`, `random`, `timestamp`
//! (4 bytes each), `protocol` (2), the payload's length (2) and the payload ciphered, then a
//! CRC-32 of all that. `1.0` ciphers with AES-128-ECB, its key `md5(timestamp shuffled + local
//! key + salt)`; `L01` with AES-256-GCM, its key the SHA-256 of the same, its nonce from `seq`,
//! `random` and `timestamp`, the nonces of the hello in the authenticated data.

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes128, Aes256};
use breezone_module_sdk::serde_json;
use md5::{Digest, Md5};
use sha2::Sha256;

const SALT: &[u8] = b"TXdfu$jyZ#TZHsg4";
const BROADCAST_TOKEN: &[u8; 16] = b"qWKYcdQWrbm9hPqe";

pub const HELLO_REQUEST: u16 = 0;
pub const HELLO_RESPONSE: u16 = 1;
pub const GENERAL_REQUEST: u16 = 4;

pub const V1: [u8; 3] = *b"1.0";
pub const L01: [u8; 3] = *b"L01";

#[derive(Debug, Clone, PartialEq)]
pub struct Msg {
    pub version: [u8; 3],
    pub seq: u32,
    pub random: u32,
    pub timestamp: u32,
    pub protocol: u16,
    pub payload: Option<Vec<u8>>,
}

/// What ciphers the frames of a connection.
#[derive(Debug, Clone, Copy)]
pub struct Keys<'a> {
    pub local_key: &'a str,
    pub connect_nonce: u32,
    /// The robot's nonce, once it answered the hello.
    pub ack_nonce: Option<u32>,
}

/// The timestamp as the key wants it: its 8 hex digits shuffled.
pub fn encode_timestamp(t: u32) -> [u8; 8] {
    let hex = format!("{t:08x}");
    let h = hex.as_bytes();
    [5, 6, 3, 7, 1, 2, 0, 4].map(|i| h[i])
}

fn key_material(local_key: &str, t: u32) -> Vec<u8> {
    let mut m = encode_timestamp(t).to_vec();
    m.extend(local_key.as_bytes());
    m.extend(SALT);
    m
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for b in data {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

pub fn ecb_encrypt(key: &[u8; 16], plain: &[u8]) -> Vec<u8> {
    let c = Aes128::new(&(*key).into());
    let pad = 16 - plain.len() % 16;
    let mut data = plain.to_vec();
    data.extend(std::iter::repeat_n(pad as u8, pad));
    let mut out = Vec::with_capacity(data.len());
    for ch in data.chunks(16) {
        let b: [u8; 16] = ch.try_into().unwrap_or([0; 16]);
        let mut block = b.into();
        c.encrypt_block(&mut block);
        out.extend(<[u8; 16]>::from(block));
    }
    out
}

/// The plain text, its padding removed; `None` with a wrong key.
pub fn ecb_decrypt(key: &[u8; 16], data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || !data.len().is_multiple_of(16) {
        return None;
    }
    let c = Aes128::new(&(*key).into());
    let mut out = Vec::with_capacity(data.len());
    for ch in data.chunks(16) {
        let b: [u8; 16] = ch.try_into().ok()?;
        let mut block = b.into();
        c.decrypt_block(&mut block);
        out.extend(<[u8; 16]>::from(block));
    }
    let pad = *out.last()? as usize;
    if !(1..=16).contains(&pad) || out[out.len() - pad..].iter().any(|b| *b as usize != pad) {
        return None;
    }
    out.truncate(out.len() - pad);
    Some(out)
}

/// Multiplication in GF(2^128), as GCM defines it.
fn gmul(x: u128, y: u128) -> u128 {
    const R: u128 = 0xE1 << 120;
    let (mut z, mut v) = (0u128, y);
    for i in 0..128 {
        if (x >> (127 - i)) & 1 == 1 {
            z ^= v;
        }
        v = if v & 1 == 1 { (v >> 1) ^ R } else { v >> 1 };
    }
    z
}

fn ghash(h: u128, aad: &[u8], data: &[u8]) -> u128 {
    let mut y = 0u128;
    for part in [aad, data] {
        for ch in part.chunks(16) {
            let mut b = [0u8; 16];
            b[..ch.len()].copy_from_slice(ch);
            y = gmul(y ^ u128::from_be_bytes(b), h);
        }
    }
    let lengths = (((aad.len() as u128) * 8) << 64) | ((data.len() as u128) * 8);
    gmul(y ^ lengths, h)
}

struct Gcm {
    c: Aes256,
    h: u128,
    j0: u128,
}

impl Gcm {
    fn new(key: &[u8; 32], nonce: &[u8; 12]) -> Gcm {
        let c = Aes256::new(&(*key).into());
        let mut j0 = [0u8; 16];
        j0[..12].copy_from_slice(nonce);
        j0[15] = 1;
        let mut g = Gcm { c, h: 0, j0: u128::from_be_bytes(j0) };
        g.h = u128::from_be_bytes(g.block([0; 16]));
        g
    }

    fn block(&self, b: [u8; 16]) -> [u8; 16] {
        let mut block = b.into();
        self.c.encrypt_block(&mut block);
        block.into()
    }

    fn ctr(&self, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len());
        for (i, ch) in data.chunks(16).enumerate() {
            let counter = (self.j0 & !0xFFFF_FFFF) | ((self.j0 as u32).wrapping_add(i as u32 + 1) as u128);
            let ks = self.block(counter.to_be_bytes());
            out.extend(ch.iter().zip(ks).map(|(a, b)| a ^ b));
        }
        out
    }

    fn tag(&self, aad: &[u8], data: &[u8]) -> [u8; 16] {
        (ghash(self.h, aad, data) ^ u128::from_be_bytes(self.block(self.j0.to_be_bytes()))).to_be_bytes()
    }
}

/// The cipher text followed by its tag.
pub fn gcm_encrypt(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], plain: &[u8]) -> Vec<u8> {
    let g = Gcm::new(key, nonce);
    let mut data = g.ctr(plain);
    let tag = g.tag(aad, &data);
    data.extend(tag);
    data
}

pub fn gcm_decrypt(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() < 16 {
        return None;
    }
    let (data, tag) = sealed.split_at(sealed.len() - 16);
    let g = Gcm::new(key, nonce);
    let expected = g.tag(aad, data);
    if expected.iter().zip(tag).fold(0u8, |acc, (a, b)| acc | (a ^ b)) != 0 {
        return None;
    }
    Some(g.ctr(data))
}

fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

fn ecb_key(local_key: &str, t: u32) -> [u8; 16] {
    Md5::digest(key_material(local_key, t)).into()
}

fn l01_nonce(m: &Msg) -> [u8; 12] {
    let mut input = m.seq.to_be_bytes().to_vec();
    input.extend(m.random.to_be_bytes());
    input.extend(m.timestamp.to_be_bytes());
    let d = sha256(&input);
    d[..12].try_into().unwrap_or([0; 12])
}

fn l01_aad(m: &Msg, k: &Keys) -> Vec<u8> {
    let mut aad = m.seq.to_be_bytes().to_vec();
    aad.extend(k.connect_nonce.to_be_bytes());
    if let Some(a) = k.ack_nonce {
        aad.extend(a.to_be_bytes());
    }
    aad.extend(m.random.to_be_bytes());
    aad.extend(m.timestamp.to_be_bytes());
    aad
}

fn seal(m: &Msg, k: &Keys, plain: &[u8]) -> Vec<u8> {
    if m.version == L01 {
        gcm_encrypt(&sha256(&key_material(k.local_key, m.timestamp)), &l01_nonce(m), &l01_aad(m, k), plain)
    } else {
        ecb_encrypt(&ecb_key(k.local_key, m.timestamp), plain)
    }
}

fn open(m: &Msg, k: &Keys, sealed: &[u8]) -> Option<Vec<u8>> {
    if m.version == L01 {
        gcm_decrypt(&sha256(&key_material(k.local_key, m.timestamp)), &l01_nonce(m), &l01_aad(m, k), sealed)
    } else {
        ecb_decrypt(&ecb_key(k.local_key, m.timestamp), sealed)
    }
}

/// A frame as sent on the TCP stream, its length first.
pub fn build(m: &Msg, k: &Keys) -> Vec<u8> {
    let mut body = m.version.to_vec();
    body.extend(m.seq.to_be_bytes());
    body.extend(m.random.to_be_bytes());
    body.extend(m.timestamp.to_be_bytes());
    body.extend(m.protocol.to_be_bytes());
    if let Some(p) = &m.payload {
        let sealed = seal(m, k, p);
        body.extend((sealed.len() as u16).to_be_bytes());
        body.extend(sealed);
    }
    body.extend(crc32(&body).to_be_bytes());
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend(body);
    out
}

/// The next whole frame of `buf`, taken out of it: `Some(None)` when it cannot be read (another
/// key, a broken frame), `None` while it is not all there.
pub fn next(buf: &mut Vec<u8>, k: &Keys) -> Option<Option<Msg>> {
    let len = u32::from_be_bytes(buf.get(..4)?.try_into().ok()?) as usize;
    if len > 1 << 20 {
        // Not a length: nothing that follows can be trusted.
        buf.clear();
        return Some(None);
    }
    if buf.len() < 4 + len {
        return None;
    }
    let frame: Vec<u8> = buf.drain(..4 + len).skip(4).collect();
    Some(parse(&frame, k))
}

fn parse(f: &[u8], k: &Keys) -> Option<Msg> {
    if f.len() < 17 {
        return None;
    }
    let u32_at = |i: usize| f.get(i..i + 4).and_then(|b| b.try_into().ok()).map(u32::from_be_bytes);
    let mut m = Msg {
        version: f[..3].try_into().ok()?,
        seq: u32_at(3)?,
        random: u32_at(7)?,
        timestamp: u32_at(11)?,
        protocol: u16::from_be_bytes(f[15..17].try_into().ok()?),
        payload: None,
    };
    if f.len() >= 17 + 2 + 4 {
        let n = u16::from_be_bytes(f[17..19].try_into().ok()?) as usize;
        let sealed = f.get(19..19 + n)?;
        if crc32(&f[..19 + n]).to_be_bytes()[..] != *f.get(19 + n..23 + n)? {
            return None;
        }
        m.payload = Some(if n == 0 { vec![] } else { open(&m, k, sealed)? });
    }
    Some(m)
}

/// What a robot broadcasts every few seconds on UDP 58866: its id and address.
pub fn announce(data: &[u8]) -> Option<(String, String)> {
    let plain = if data.get(..3)? == L01 {
        // version, 6 bytes, the payload (its length first), a CRC.
        let n = u16::from_be_bytes(data.get(9..11)?.try_into().ok()?) as usize;
        let sealed = data.get(11..11 + n)?;
        let iv = sha256(&data[..9]);
        gcm_decrypt(&sha256(BROADCAST_TOKEN), iv[..12].try_into().ok()?, &[], sealed)?
    } else {
        // version, seq, protocol, the payload (its length first), a CRC.
        let n = u16::from_be_bytes(data.get(9..11)?.try_into().ok()?) as usize;
        ecb_decrypt(BROADCAST_TOKEN, data.get(11..11 + n)?)?
    };
    let v: serde_json::Value = serde_json::from_slice(&plain).ok()?;
    Some((v["duid"].as_str()?.to_string(), v["ip"].as_str()?.to_string()))
}

/// An announce as a robot sends it (for the tests).
#[cfg(test)]
pub fn make_announce(version: [u8; 3], duid: &str, ip: &str) -> Vec<u8> {
    let plain = serde_json::json!({"duid": duid, "ip": ip}).to_string();
    let mut data = version.to_vec();
    if version == L01 {
        data.extend([0, 0, 0, 7, 0, 1]);
        let iv = sha256(&data[..9]);
        let sealed = gcm_encrypt(&sha256(BROADCAST_TOKEN), &iv[..12].try_into().unwrap_or([0; 12]), &[], plain.as_bytes());
        data.extend((sealed.len() as u16).to_be_bytes());
        data.extend(sealed);
    } else {
        data.extend(7u32.to_be_bytes());
        data.extend(1u16.to_be_bytes());
        let sealed = ecb_encrypt(BROADCAST_TOKEN, plain.as_bytes());
        data.extend((sealed.len() as u16).to_be_bytes());
        data.extend(sealed);
    }
    data.extend(crc32(&data).to_be_bytes());
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timestamp_is_shuffled_as_the_robot_expects() {
        // 0x12345678 → digits 6,7,4,8,2,3,1,5.
        assert_eq!(&encode_timestamp(0x1234_5678), b"67482315");
    }

    #[test]
    fn known_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        // AES-256-GCM, test case 13 of the GCM specification: an empty text under a zero key.
        let sealed = gcm_encrypt(&[0; 32], &[0; 12], &[], &[]);
        assert_eq!(sealed, [0x53, 0x0f, 0x8a, 0xfb, 0xc7, 0x45, 0x36, 0xb9, 0xa9, 0x63, 0xb4, 0xf1, 0xc4, 0xcb, 0x73, 0x8b]);
    }

    #[test]
    fn frames_go_both_ways() {
        for version in [V1, L01] {
            let k = Keys { local_key: "abcdefghijklmnop", connect_nonce: 12345, ack_nonce: Some(54321) };
            let m = Msg { version, seq: 7, random: 99, timestamp: 1_700_000_000, protocol: GENERAL_REQUEST, payload: Some(b"{\"dps\":{}}".to_vec()) };
            let mut buf = build(&m, &k);
            buf.extend(build(&Msg { payload: None, protocol: HELLO_RESPONSE, ..m.clone() }, &k));
            assert_eq!(next(&mut buf, &k), Some(Some(m.clone())));
            assert_eq!(next(&mut buf, &k).unwrap().unwrap().protocol, HELLO_RESPONSE);
            assert!(buf.is_empty());
            // Another key reads nothing.
            let mut again = build(&m, &k);
            assert_eq!(next(&mut again, &Keys { local_key: "0000000000000000", ..k }), Some(None));
        }
    }

    #[test]
    fn announces_are_read() {
        for version in [V1, L01] {
            let a = make_announce(version, "1a2b3c", "192.168.1.40");
            assert_eq!(announce(&a), Some(("1a2b3c".into(), "192.168.1.40".into())));
        }
        assert_eq!(announce(b"nothing at all"), None);
    }
}
