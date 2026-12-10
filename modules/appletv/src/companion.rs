//! The Companion link of an Apple TV (what the iPhone's remote uses): a TCP connection kept open by
//! Breezone (`host::subscribe`), in frames of a type byte and a length on 3 bytes (big endian).
//!
//! Pairing (`PS_Start` / `PS_Next`) and its verification (`PV_Start` / `PV_Next`) carry OPACK
//! dictionaries whose `_pd` is the TLV8 of HomeKit's Pair Setup and Pair Verify. Once verified,
//! each frame is encrypted with ChaCha20-Poly1305: the key from HKDF-SHA512 of the shared secret
//! ("ClientEncrypt-main" one way, "ServerEncrypt-main" the other), the nonce the count of frames
//! of that direction (12 bytes, little endian), the 4 bytes of the header authenticated. Requests
//! are `E_OPACK` frames: `{_i: name, _t: 2, _c: content, _x: number}`, answered by `_t: 3` with
//! the same `_x`; events come as `_t: 1`.

use crate::opack::{self, O};
use crate::tlv;
use breezone_module_sdk::{host, Error, Result};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use ed25519_dalek::{Signer, SigningKey, Verifier, VerifyingKey};
use hkdf::Hkdf;
use sha2::Sha512;
use x25519_dalek::{PublicKey, StaticSecret};

pub const PS_START: u8 = 3;
pub const PS_NEXT: u8 = 4;
pub const PV_START: u8 = 5;
pub const PV_NEXT: u8 = 6;
pub const E_OPACK: u8 = 8;

pub const EVENT: i64 = 1;
pub const REQUEST: i64 = 2;
pub const RESPONSE: i64 = 3;

/// How long an answer is waited for.
const ANSWER_MS: u32 = 5_000;
const TAG: usize = 16;
const MAX_FRAME: usize = 1 << 20;

pub fn hkdf(salt: &str, ikm: &[u8], info: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    Hkdf::<Sha512>::new(Some(salt.as_bytes()), ikm).expand(info.as_bytes(), &mut out).expect("32 bytes");
    out
}

/// The nonce of a pairing message ("PS-Msg05"): 4 zero bytes, then the 8 of its label.
fn label(text: &str) -> Nonce {
    let mut n = [0u8; 12];
    n[4..].copy_from_slice(&text.as_bytes()[..8]);
    Nonce::from(n)
}

/// The nonce of the n-th frame of a direction.
fn counter(n: u64) -> Nonce {
    let mut b = [0u8; 12];
    b[..8].copy_from_slice(&n.to_le_bytes());
    Nonce::from(b)
}

fn seal(key: &[u8; 32], nonce: &Nonce, aad: &[u8], plain: &[u8]) -> Vec<u8> {
    ChaCha20Poly1305::new_from_slice(key).expect("32-byte key").encrypt(nonce, Payload { msg: plain, aad }).expect("encryption")
}

fn open(key: &[u8; 32], nonce: &Nonce, aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>> {
    ChaCha20Poly1305::new_from_slice(key)
        .expect("32-byte key")
        .decrypt(nonce, Payload { msg: sealed, aad })
        .map_err(|_| Error::Unreachable("cannot decrypt the Apple TV's answer".into()))
}

pub fn seal_label(key: &[u8; 32], text: &str, plain: &[u8]) -> Vec<u8> {
    seal(key, &label(text), &[], plain)
}

pub fn open_label(key: &[u8; 32], text: &str, sealed: &[u8]) -> Result<Vec<u8>> {
    open(key, &label(text), &[], sealed)
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("random bytes");
    b
}

/// A frame: its header and its payload.
pub fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
    let n = payload.len() as u32;
    let mut out = vec![kind, (n >> 16) as u8, (n >> 8) as u8, n as u8];
    out.extend_from_slice(payload);
    out
}

/// A frame received: its type, its header, its payload.
pub type Frame = (u8, [u8; 4], Vec<u8>);

/// The first whole frame of `buf`, taken out.
pub fn take_frame(buf: &mut Vec<u8>) -> Result<Option<Frame>> {
    if buf.len() < 4 {
        return Ok(None);
    }
    let n = usize::from(buf[1]) << 16 | usize::from(buf[2]) << 8 | usize::from(buf[3]);
    if n > MAX_FRAME {
        return Err(Error::Unreachable("frame too long".into()));
    }
    if buf.len() < 4 + n {
        return Ok(None);
    }
    let header = [buf[0], buf[1], buf[2], buf[3]];
    let payload = buf[4..4 + n].to_vec();
    buf.drain(..4 + n);
    Ok(Some((header[0], header, payload)))
}

/// What Breezone keeps of a pairing: its own identity and the Apple TV's.
#[derive(Debug, Clone, PartialEq)]
pub struct Credentials {
    /// The Apple TV's identifier and long-term public key.
    pub atv_id: Vec<u8>,
    pub atv_ltpk: [u8; 32],
    /// Breezone's identifier and long-term secret key.
    pub client_id: Vec<u8>,
    pub client_ltsk: [u8; 32],
}

impl Credentials {
    pub fn to_json(&self) -> breezone_module_sdk::Value {
        breezone_module_sdk::json!({
            "atv_id": hex::encode(&self.atv_id),
            "atv_ltpk": hex::encode(self.atv_ltpk),
            "client_id": hex::encode(&self.client_id),
            "client_ltsk": hex::encode(self.client_ltsk),
        })
    }

    pub fn from_json(v: &breezone_module_sdk::Value) -> Option<Self> {
        let get = |k: &str| v[k].as_str().and_then(|s| hex::decode(s).ok());
        Some(Self { atv_id: get("atv_id")?, atv_ltpk: get("atv_ltpk")?.try_into().ok()?, client_id: get("client_id")?, client_ltsk: get("client_ltsk")?.try_into().ok()? })
    }
}

struct Keys {
    write: [u8; 32],
    read: [u8; 32],
    written: u64,
    read_count: u64,
}

/// An OPACK message received outside of an answer: an event, kept to be handled.
pub type Event = (String, O);

pub struct Conn {
    pub subscription: u32,
    raw: Vec<u8>,
    keys: Option<Keys>,
    next_x: i64,
    pub events: Vec<Event>,
}

impl Drop for Conn {
    fn drop(&mut self) {
        host::unsubscribe(self.subscription);
    }
}

/// The pairing data of an answer, its error told.
fn pairing_data(answer: &O) -> Result<Vec<(u8, Vec<u8>)>> {
    let pd = answer.get("_pd").and_then(O::as_bytes).ok_or_else(|| Error::Unreachable("no pairing data in the answer".into()))?;
    let items = tlv::decode(pd).map_err(Error::Unreachable)?;
    if let Some(code) = tlv::get(&items, tlv::ERROR) {
        return Err(match code.first() {
            // Authentication: the code typed is not the one shown.
            Some(2) => Error::Invalid("CODE".into()),
            Some(3) => Error::Invalid("the Apple TV refuses: too many attempts, try again later".into()),
            Some(6) => Error::Invalid("the Apple TV is busy with another pairing".into()),
            c => Error::Invalid(format!("the Apple TV refuses the pairing (error {})", c.copied().unwrap_or(0))),
        });
    }
    Ok(items)
}

impl Conn {
    /// `addr`: "ip:port" of its Companion service.
    pub fn connect(addr: &str) -> Result<Self> {
        let subscription = host::subscribe(&format!("tcp://{addr}"))?;
        Ok(Self { subscription, raw: vec![], keys: None, next_x: i64::from(u16::from_be_bytes(random::<2>())), events: vec![] })
    }

    /// What came on the connection between calls.
    pub fn received(&mut self, data: &[u8]) {
        self.raw.extend_from_slice(data);
    }

    pub fn send(&mut self, kind: u8, payload: &[u8]) -> Result<()> {
        let out = match self.keys.as_mut() {
            Some(k) if !payload.is_empty() => {
                let n = (payload.len() + TAG) as u32;
                let header = [kind, (n >> 16) as u8, (n >> 8) as u8, n as u8];
                let sealed = seal(&k.write, &counter(k.written), &header, payload);
                k.written += 1;
                let mut out = header.to_vec();
                out.extend(sealed);
                out
            }
            _ => frame(kind, payload),
        };
        host::send(self.subscription, &out).map_err(|_| Error::Unreachable("the Apple TV closed the connection".into()))
    }

    /// The next whole frame already received, decrypted: (type, OPACK).
    fn try_frame(&mut self) -> Result<Option<(u8, O)>> {
        let Some((kind, header, mut payload)) = take_frame(&mut self.raw)? else { return Ok(None) };
        if let Some(k) = self.keys.as_mut() {
            if !payload.is_empty() {
                payload = open(&k.read, &counter(k.read_count), &header, &payload)?;
                k.read_count += 1;
            }
        }
        if payload.is_empty() {
            return Ok(Some((kind, O::Null)));
        }
        Ok(Some((kind, opack::unpack(&payload).map_err(Error::Unreachable)?)))
    }

    /// The frames received so far: the events kept, the rest dropped (an answer no one waits for).
    pub fn drain(&mut self) -> Result<()> {
        while let Some((kind, o)) = self.try_frame()? {
            self.keep_event(kind, o);
        }
        Ok(())
    }

    fn keep_event(&mut self, kind: u8, o: O) {
        if kind == E_OPACK && o.get("_t").and_then(O::as_i64) == Some(EVENT) {
            if let Some(name) = o.get("_i").and_then(O::as_str) {
                let content = o.get("_c").cloned().unwrap_or(O::Null);
                self.events.push((name.to_string(), content));
            }
        }
    }

    /// The next frame accepted by `wanted`, waited for during the call; events met are kept.
    fn wait(&mut self, wanted: impl Fn(u8, &O) -> bool) -> Result<O> {
        let until = host::now() + i64::from(ANSWER_MS / 1000) + 1;
        loop {
            while let Some((kind, o)) = self.try_frame()? {
                if wanted(kind, &o) {
                    return Ok(o);
                }
                self.keep_event(kind, o);
            }
            if host::now() > until {
                return Err(Error::Unreachable("no answer from the Apple TV".into()));
            }
            let more = host::receive(self.subscription, ANSWER_MS)?;
            self.raw.extend_from_slice(&more);
        }
    }

    /// A step of a pairing or of its verification: its answer comes as `PS_Next` / `PV_Next`.
    pub fn auth(&mut self, kind: u8, message: &O) -> Result<O> {
        let answer_kind = match kind {
            PS_START => PS_NEXT,
            PV_START => PV_NEXT,
            k => k,
        };
        self.send(kind, &opack::pack(message))?;
        self.wait(|k, _| k == answer_kind)
    }

    /// A request and its answer (its `_c`).
    pub fn request(&mut self, name: &str, content: O) -> Result<O> {
        let x = self.next_x;
        self.next_x += 1;
        let message = O::dict([("_i", O::s(name)), ("_t", O::Int(REQUEST)), ("_c", content), ("_x", O::Int(x))]);
        self.send(E_OPACK, &opack::pack(&message))?;
        let answer = self.wait(|k, o| k == E_OPACK && o.get("_t").and_then(O::as_i64) == Some(RESPONSE) && o.get("_x").and_then(O::as_i64) == Some(x))?;
        if let Some(why) = answer.get("_em").and_then(O::as_str) {
            return Err(Error::Invalid(format!("{name}: {why}")));
        }
        Ok(answer.get("_c").cloned().unwrap_or(O::Null))
    }

    /// An event sent, nothing answered.
    pub fn event(&mut self, name: &str, content: O) -> Result<()> {
        let x = self.next_x;
        self.next_x += 1;
        let message = O::dict([("_i", O::s(name)), ("_t", O::Int(EVENT)), ("_c", content), ("_x", O::Int(x))]);
        self.send(E_OPACK, &opack::pack(&message))
    }

    /// Pair Verify: both sides prove who they are with their long-term keys and agree on the keys
    /// of the encrypted link.
    pub fn verify(addr: &str, c: &Credentials) -> Result<Self> {
        let mut conn = Self::connect(addr)?;
        let secret = StaticSecret::from(random::<32>());
        let public = PublicKey::from(&secret);
        let m1 = tlv::encode(&[(tlv::STATE, &[1]), (tlv::PUBLIC_KEY, public.as_bytes())]);
        let m2 = pairing_data(&conn.auth(PV_START, &O::dict([("_pd", O::Bytes(m1)), ("_auTy", O::Int(4))]))?)?;
        let their: [u8; 32] = tlv::get(&m2, tlv::PUBLIC_KEY).and_then(|k| k.try_into().ok()).ok_or_else(|| Error::Unreachable("pair-verify: no public key".into()))?;
        let shared = secret.diffie_hellman(&PublicKey::from(their));
        let key = hkdf("Pair-Verify-Encrypt-Salt", shared.as_bytes(), "Pair-Verify-Encrypt-Info");
        let sealed = tlv::get(&m2, tlv::ENCRYPTED_DATA).ok_or_else(|| Error::Unreachable("pair-verify: no data".into()))?;
        let inner = tlv::decode(&open_label(&key, "PV-Msg02", sealed)?).map_err(Error::Unreachable)?;
        let id = tlv::get(&inner, tlv::IDENTIFIER).unwrap_or_default();
        if id != c.atv_id.as_slice() {
            return Err(Error::Invalid("another Apple TV answers at this address: add it again".into()));
        }
        let signature =
            tlv::get(&inner, tlv::SIGNATURE).and_then(|s| ed25519_dalek::Signature::from_slice(s).ok()).ok_or_else(|| Error::Unreachable("pair-verify: no signature".into()))?;
        let mut info = their.to_vec();
        info.extend_from_slice(id);
        info.extend_from_slice(public.as_bytes());
        let atv = VerifyingKey::from_bytes(&c.atv_ltpk).map_err(|_| Error::Invalid("the Apple TV's key kept is invalid: add it again".into()))?;
        atv.verify(&info, &signature).map_err(|_| Error::Invalid("the Apple TV's signature does not match its pairing: add it again".into()))?;

        let me = SigningKey::from_bytes(&c.client_ltsk);
        let mut info = public.as_bytes().to_vec();
        info.extend_from_slice(&c.client_id);
        info.extend_from_slice(&their);
        let mine = tlv::encode(&[(tlv::IDENTIFIER, &c.client_id), (tlv::SIGNATURE, &me.sign(&info).to_bytes())]);
        let m3 = tlv::encode(&[(tlv::STATE, &[3]), (tlv::ENCRYPTED_DATA, &seal_label(&key, "PV-Msg03", &mine))]);
        // A refusal now: the Apple TV no longer knows Breezone (removed in its settings).
        pairing_data(&conn.auth(PV_NEXT, &O::dict([("_pd", O::Bytes(m3))]))?).map_err(|_| Error::Invalid("the Apple TV no longer knows Breezone: add it again".into()))?;
        conn.keys = Some(Keys { write: hkdf("", shared.as_bytes(), "ClientEncrypt-main"), read: hkdf("", shared.as_bytes(), "ServerEncrypt-main"), written: 0, read_count: 0 });
        Ok(conn)
    }
}

/// A pairing started: the Apple TV shows its code and waits for the proof on this connection.
pub struct PairSetup {
    pub addr: String,
    conn: Conn,
    salt: Vec<u8>,
    b_pub: Vec<u8>,
}

impl PairSetup {
    pub fn start(addr: &str) -> Result<Self> {
        let mut conn = Conn::connect(addr)?;
        let m1 = tlv::encode(&[(tlv::METHOD, &[0]), (tlv::STATE, &[1])]);
        let m2 = pairing_data(&conn.auth(PS_START, &O::dict([("_pd", O::Bytes(m1)), ("_pwTy", O::Int(1))]))?)?;
        let salt = tlv::get(&m2, tlv::SALT).ok_or_else(|| Error::Unreachable("pair-setup: no salt".into()))?.to_vec();
        let b_pub = tlv::get(&m2, tlv::PUBLIC_KEY).ok_or_else(|| Error::Unreachable("pair-setup: no public key".into()))?.to_vec();
        Ok(Self { addr: addr.to_string(), conn, salt, b_pub })
    }

    /// With the code shown: Breezone's identity given, the Apple TV's taken.
    pub fn finish(self, code: &str, name: &str) -> Result<Credentials> {
        let Self { mut conn, salt, b_pub, .. } = self;
        let client = crate::srp::Client::new(&random::<32>());
        let agreed = client.agree(&salt, &b_pub, code).map_err(Error::Unreachable)?;
        let m3 = tlv::encode(&[(tlv::STATE, &[3]), (tlv::PUBLIC_KEY, &client.public), (tlv::PROOF, &agreed.proof)]);
        let m4 = pairing_data(&conn.auth(PS_NEXT, &O::dict([("_pd", O::Bytes(m3)), ("_pwTy", O::Int(1))]))?)?;
        if tlv::get(&m4, tlv::PROOF) != Some(agreed.expected.as_slice()) {
            return Err(Error::Invalid("CODE".into()));
        }

        let client_id = crate::uuid_v4(random::<16>()).into_bytes();
        let me = SigningKey::from_bytes(&random::<32>());
        let ltpk = me.verifying_key().to_bytes();
        let x = hkdf("Pair-Setup-Controller-Sign-Salt", &agreed.key, "Pair-Setup-Controller-Sign-Info");
        let mut info = x.to_vec();
        info.extend_from_slice(&client_id);
        info.extend_from_slice(&ltpk);
        let signature = me.sign(&info).to_bytes();
        let shown = opack::pack(&O::dict([("name", O::s(name))]));
        let inner = tlv::encode(&[(tlv::IDENTIFIER, &client_id), (tlv::PUBLIC_KEY, &ltpk), (tlv::SIGNATURE, &signature), (tlv::NAME, &shown)]);
        let key = hkdf("Pair-Setup-Encrypt-Salt", &agreed.key, "Pair-Setup-Encrypt-Info");
        let m5 = tlv::encode(&[(tlv::STATE, &[5]), (tlv::ENCRYPTED_DATA, &seal_label(&key, "PS-Msg05", &inner))]);
        let m6 = pairing_data(&conn.auth(PS_NEXT, &O::dict([("_pd", O::Bytes(m5)), ("_pwTy", O::Int(1))]))?)?;

        let sealed = tlv::get(&m6, tlv::ENCRYPTED_DATA).ok_or_else(|| Error::Unreachable("pair-setup: no data".into()))?;
        let inner = tlv::decode(&open_label(&key, "PS-Msg06", sealed)?).map_err(Error::Unreachable)?;
        let atv_id = tlv::get(&inner, tlv::IDENTIFIER).ok_or_else(|| Error::Unreachable("pair-setup: no identifier".into()))?.to_vec();
        let atv_ltpk: [u8; 32] = tlv::get(&inner, tlv::PUBLIC_KEY).and_then(|k| k.try_into().ok()).ok_or_else(|| Error::Unreachable("pair-setup: no key".into()))?;
        let signature =
            tlv::get(&inner, tlv::SIGNATURE).and_then(|s| ed25519_dalek::Signature::from_slice(s).ok()).ok_or_else(|| Error::Unreachable("pair-setup: no signature".into()))?;
        let x = hkdf("Pair-Setup-Accessory-Sign-Salt", &agreed.key, "Pair-Setup-Accessory-Sign-Info");
        let mut info = x.to_vec();
        info.extend_from_slice(&atv_id);
        info.extend_from_slice(&atv_ltpk);
        VerifyingKey::from_bytes(&atv_ltpk).and_then(|k| k.verify(&info, &signature)).map_err(|_| Error::Unreachable("the Apple TV's signature does not match".into()))?;
        Ok(Credentials { atv_id, atv_ltpk, client_id, client_ltsk: me.to_bytes() })
    }
}
