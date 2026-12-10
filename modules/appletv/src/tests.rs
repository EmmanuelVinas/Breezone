//! The Apple TV module on the testing bench, against Apple TVs played by the bench: the pairing
//! with its code, the verification, the encrypted link and the requests of the remote, frame by
//! frame.

use super::*;
use crate::companion::{frame, hkdf, open_label, seal_label, take_frame, E_OPACK, PS_NEXT, PS_START, PV_NEXT, PV_START};
use breezone_module_sdk::testing;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use ed25519_dalek::{Signer, SigningKey, Verifier, VerifyingKey};
use std::collections::HashMap;
use std::rc::Rc;
use x25519_dalek::{PublicKey, StaticSecret};

const MANIFEST: &str = include_str!("../manifest.json");

fn nonce(n: u64) -> Nonce {
    let mut b = [0u8; 12];
    b[..8].copy_from_slice(&n.to_le_bytes());
    Nonce::from(b)
}

/// (key read, key written, frames read, frames written)
type Keys = ([u8; 32], [u8; 32], u64, u64);

/// What a connection with the bench's Apple TV is at.
#[derive(Default)]
struct Session {
    buf: Vec<u8>,
    srp: Option<srp::Server>,
    srp_key: Vec<u8>,
    verify: Option<(StaticSecret, [u8; 32], [u8; 32])>,
    keys: Option<Keys>,
}

/// A controller an Apple TV knows: (id, key, name shown).
type Known = (Vec<u8>, [u8; 32], String);

/// An Apple TV on the bench.
struct Tv {
    pin: String,
    id: Vec<u8>,
    key: SigningKey,
    known: RefCell<Vec<Known>>,
    sessions: RefCell<HashMap<u32, Session>>,
    /// The requests it was sent (`_i`, then `_c` as debug).
    requests: RefCell<Vec<(String, String)>>,
    state: i64,
    volume: Option<f64>,
    apps: Vec<(&'static str, &'static str)>,
}

impl Tv {
    fn new(pin: &str, seed: u8) -> Self {
        Tv {
            pin: pin.into(),
            id: format!("ATV-{seed}").into_bytes(),
            key: SigningKey::from_bytes(&[seed; 32]),
            known: RefCell::default(),
            sessions: RefCell::default(),
            requests: RefCell::default(),
            state: 3,
            volume: Some(0.25),
            apps: vec![("com.netflix.Netflix", "Netflix"), ("com.apple.TVWatchList", "TV")],
        }
    }

    fn requests(&self) -> Vec<String> {
        self.requests.borrow().iter().map(|(i, _)| i.clone()).collect()
    }

    fn auth_reply(kind: u8, items: &[(u8, &[u8])]) -> Vec<u8> {
        frame(kind, &opack::pack(&O::dict([("_pd", O::Bytes(tlv::encode(items)))])))
    }

    /// Answers what came on a connection.
    fn answer(&self, sub: u32, data: &[u8]) -> Vec<Vec<u8>> {
        let mut sessions = self.sessions.borrow_mut();
        let s = sessions.entry(sub).or_default();
        s.buf.extend_from_slice(data);
        let mut out = vec![];
        while let Some((kind, header, mut payload)) = take_frame(&mut s.buf).unwrap() {
            if let Some((read, _, n, _)) = s.keys.as_mut() {
                let plain = ChaCha20Poly1305::new_from_slice(read).unwrap().decrypt(&nonce(*n), Payload { msg: &payload, aad: &header }).expect("Breezone's frame decrypts");
                *n += 1;
                payload = plain;
            }
            let o = opack::unpack(&payload).unwrap();
            match kind {
                PS_START | PS_NEXT | PV_START | PV_NEXT => out.extend(self.auth(s, kind, &o)),
                E_OPACK => {
                    if let Some(reply) = self.request(&o) {
                        let plain = opack::pack(&reply);
                        let (_, write, _, n) = s.keys.as_mut().expect("encrypted");
                        let len = (plain.len() + 16) as u32;
                        let header = [E_OPACK, (len >> 16) as u8, (len >> 8) as u8, len as u8];
                        let sealed = ChaCha20Poly1305::new_from_slice(write).unwrap().encrypt(&nonce(*n), Payload { msg: &plain, aad: &header }).unwrap();
                        *n += 1;
                        let mut f = header.to_vec();
                        f.extend(sealed);
                        out.push(f);
                    }
                }
                k => panic!("unexpected frame {k}"),
            }
        }
        out
    }

    fn auth(&self, s: &mut Session, kind: u8, o: &O) -> Option<Vec<u8>> {
        let items = tlv::decode(o.get("_pd")?.as_bytes()?).unwrap();
        let state = tlv::get(&items, tlv::STATE)?[0];
        match (kind, state) {
            (PS_START, 1) => {
                assert_eq!(o.get("_pwTy").and_then(O::as_i64), Some(1));
                let server = srp::Server::new(&[9; 16], &self.pin, &[3; 32]);
                let reply = Self::auth_reply(PS_NEXT, &[(tlv::STATE, &[2]), (tlv::SALT, &server.salt), (tlv::PUBLIC_KEY, &server.public)]);
                s.srp = Some(server);
                Some(reply)
            }
            (PS_NEXT, 3) => {
                let server = s.srp.as_ref()?;
                match server.verify(tlv::get(&items, tlv::PUBLIC_KEY)?, tlv::get(&items, tlv::PROOF)?) {
                    Some((key, m2)) => {
                        s.srp_key = key;
                        Some(Self::auth_reply(PS_NEXT, &[(tlv::STATE, &[4]), (tlv::PROOF, &m2)]))
                    }
                    None => Some(Self::auth_reply(PS_NEXT, &[(tlv::STATE, &[4]), (tlv::ERROR, &[2])])),
                }
            }
            (PS_NEXT, 5) => {
                let key = hkdf("Pair-Setup-Encrypt-Salt", &s.srp_key, "Pair-Setup-Encrypt-Info");
                let inner = tlv::decode(&open_label(&key, "PS-Msg05", tlv::get(&items, tlv::ENCRYPTED_DATA)?).unwrap()).unwrap();
                let (id, ltpk, sig) = (tlv::get(&inner, tlv::IDENTIFIER)?, tlv::get(&inner, tlv::PUBLIC_KEY)?, tlv::get(&inner, tlv::SIGNATURE)?);
                let x = hkdf("Pair-Setup-Controller-Sign-Salt", &s.srp_key, "Pair-Setup-Controller-Sign-Info");
                let mut info = x.to_vec();
                info.extend_from_slice(id);
                info.extend_from_slice(ltpk);
                let ltpk: [u8; 32] = ltpk.try_into().unwrap();
                VerifyingKey::from_bytes(&ltpk).unwrap().verify(&info, &ed25519_dalek::Signature::from_slice(sig).unwrap()).expect("Breezone's signature");
                let shown = opack::unpack(tlv::get(&inner, tlv::NAME)?).unwrap();
                self.known.borrow_mut().push((id.to_vec(), ltpk, shown.get("name")?.as_str()?.to_string()));
                let x = hkdf("Pair-Setup-Accessory-Sign-Salt", &s.srp_key, "Pair-Setup-Accessory-Sign-Info");
                let mine = self.key.verifying_key().to_bytes();
                let mut info = x.to_vec();
                info.extend_from_slice(&self.id);
                info.extend_from_slice(&mine);
                let sig = self.key.sign(&info).to_bytes();
                let inner = tlv::encode(&[(tlv::IDENTIFIER, &self.id), (tlv::PUBLIC_KEY, &mine), (tlv::SIGNATURE, &sig)]);
                Some(Self::auth_reply(PS_NEXT, &[(tlv::STATE, &[6]), (tlv::ENCRYPTED_DATA, &seal_label(&key, "PS-Msg06", &inner))]))
            }
            (PV_START, 1) => {
                assert_eq!(o.get("_auTy").and_then(O::as_i64), Some(4));
                let their: [u8; 32] = tlv::get(&items, tlv::PUBLIC_KEY)?.try_into().ok()?;
                let secret = StaticSecret::from([5u8; 32]);
                let public = PublicKey::from(&secret).to_bytes();
                let shared = secret.diffie_hellman(&PublicKey::from(their)).to_bytes();
                let mut info = public.to_vec();
                info.extend_from_slice(&self.id);
                info.extend_from_slice(&their);
                let inner = tlv::encode(&[(tlv::IDENTIFIER, &self.id), (tlv::SIGNATURE, &self.key.sign(&info).to_bytes())]);
                let key = hkdf("Pair-Verify-Encrypt-Salt", &shared, "Pair-Verify-Encrypt-Info");
                s.verify = Some((secret, their, shared));
                Some(Self::auth_reply(PV_NEXT, &[(tlv::STATE, &[2]), (tlv::PUBLIC_KEY, &public), (tlv::ENCRYPTED_DATA, &seal_label(&key, "PV-Msg02", &inner))]))
            }
            (PV_NEXT, 3) => {
                let (secret, their, shared) = s.verify.take()?;
                let key = hkdf("Pair-Verify-Encrypt-Salt", &shared, "Pair-Verify-Encrypt-Info");
                let inner = tlv::decode(&open_label(&key, "PV-Msg03", tlv::get(&items, tlv::ENCRYPTED_DATA)?).ok()?).unwrap();
                let id = tlv::get(&inner, tlv::IDENTIFIER)?;
                let sig = ed25519_dalek::Signature::from_slice(tlv::get(&inner, tlv::SIGNATURE)?).ok()?;
                let mut info = their.to_vec();
                info.extend_from_slice(id);
                info.extend_from_slice(PublicKey::from(&secret).as_bytes());
                let known = self.known.borrow().iter().any(|(k, ltpk, _)| k == id && VerifyingKey::from_bytes(ltpk).is_ok_and(|v| v.verify(&info, &sig).is_ok()));
                if !known {
                    return Some(Self::auth_reply(PV_NEXT, &[(tlv::STATE, &[4]), (tlv::ERROR, &[2])]));
                }
                s.keys = Some((hkdf("", &shared, "ClientEncrypt-main"), hkdf("", &shared, "ServerEncrypt-main"), 0, 0));
                Some(Self::auth_reply(PV_NEXT, &[(tlv::STATE, &[4])]))
            }
            _ => panic!("unexpected pairing step {kind}/{state}"),
        }
    }

    fn request(&self, o: &O) -> Option<O> {
        let name = o.get("_i")?.as_str()?.to_string();
        let c = o.get("_c").cloned().unwrap_or(O::Null);
        self.requests.borrow_mut().push((name.clone(), format!("{c:?}")));
        if o.get("_t").and_then(O::as_i64) == Some(companion::EVENT) {
            return None;
        }
        let content = match name.as_str() {
            "_sessionStart" => O::dict([("_sid", O::Int(77))]),
            "FetchAttentionState" => O::dict([("state", O::Int(self.state))]),
            "FetchLaunchableApplicationsEvent" => O::Dict(self.apps.iter().map(|(id, n)| (O::s(id), O::s(n))).collect()),
            "_mcc" => match self.volume {
                Some(v) => O::dict([("_vol", O::Float(v))]),
                None => return Some(O::dict([("_em", O::s("No volume control")), ("_t", O::Int(3)), ("_x", o.get("_x")?.clone())])),
            },
            "TVRCSessionStart" => return Some(O::dict([("_em", O::s("No request handler")), ("_t", O::Int(3)), ("_x", o.get("_x")?.clone())])),
            _ => O::dict([]),
        };
        Some(O::dict([("_c", content), ("_t", O::Int(3)), ("_x", o.get("_x")?.clone())]))
    }
}

/// Apple TVs on the bench, by address: each answers the connections opened to it.
fn bench(tvs: Vec<(&'static str, Rc<Tv>)>) {
    testing::answer_sent(move |sub, data| {
        let url = testing::subscribed()[sub as usize - 1].clone();
        tvs.iter().find(|(addr, _)| url == format!("tcp://{addr}")).map(|(_, tv)| tv.answer(sub, data)).unwrap_or_default()
    });
}

fn pair(addr: &str, code: &str) -> Result<Paired> {
    AppleTv::pair("start", json!({"host": addr, "lang": "fr"}))?;
    AppleTv::pair("finish", json!({"host": addr, "lang": "fr", "code": code}))
}

/// A paired source: (config, secret).
fn paired(addr: &str, code: &str) -> (Value, Value) {
    match pair(addr, code).unwrap() {
        Paired::Done(s) => (breezone_module_sdk::serde_json::from_str(&s.config).unwrap(), breezone_module_sdk::serde_json::from_str(&s.secret).unwrap()),
        other => panic!("{other:?}"),
    }
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = breezone_module_sdk::serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(m["id"], "appletv");
    assert_eq!(m["pairing"], "code");
    assert_eq!(m["pairing_code"]["length"], 4);
    assert_eq!(m["discovery"]["mdns"][0]["service"], SERVICE);
    assert_eq!(m["permissions"]["network"]["mdns"][0], SERVICE);
}

/// Paired with the code it shows (a wrong one refused), then driven through the encrypted link:
/// its state, its volume, its apps, the keys of the remote, sleep and wake, an app opened.
#[test]
fn paired_with_its_code_then_driven() {
    testing::reset();
    let tv = Rc::new(Tv::new("4821", 1));
    bench(vec![("10.0.0.40:49153", tv.clone())]);
    match pair("10.0.0.40:49153", "1234") {
        Err(Error::Invalid(m)) => assert!(m.contains("nouveau code"), "{m}"),
        other => panic!("a wrong code: {other:?}"),
    }
    assert!(tv.known.borrow().is_empty());
    let (config, secret) = paired("10.0.0.40:49153", "48 21");
    assert_eq!(tv.known.borrow()[0].2, "Breezone", "listed by its name on the Apple TV");
    assert_eq!(config["host"], "10.0.0.40:49153");

    let atv: AppleTv = testing::open(config, Some(secret));
    let states = testing::check(&atv, MANIFEST);
    let s = &states["tv"];
    assert_eq!((s["on"].clone(), s["volume"].clone()), (json!(true), json!(25)));
    assert_eq!(s["apps"], json!(["Netflix", "TV"]));
    let asked = tv.requests();
    assert_eq!(asked[..3], ["_systemInfo", "_touchStart", "_sessionStart"], "the session the remote needs: {asked:?}");
    assert!(asked.contains(&"_interest".to_string()));

    let before = tv.requests().len();
    atv.act("tv", "media.tv", "key", &params(json!({"key": "ok"}))).unwrap();
    atv.act("tv", "media.tv", "launch_app", &params(json!({"app": "Netflix"}))).unwrap();
    atv.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    atv.act("tv", "media.tv", "set", &params(json!({"volume": 40}))).unwrap();
    let r = tv.requests.borrow()[before..].to_vec();
    assert_eq!(r[0].0, "_hidC");
    assert!(r[0].1.contains("Int(1)") && r[0].1.contains("Int(6)"), "pressed: {:?}", r[0]);
    assert!(r[1].1.contains("Int(2)") && r[1].1.contains("Int(6)"), "released: {:?}", r[1]);
    assert_eq!(r[2].0, "_launchApp");
    assert!(r[2].1.contains("com.netflix.Netflix"));
    assert!(r[3].0 == "_hidC" && r[3].1.contains("Int(12)"), "sleep: {:?}", r[3]);
    assert!(r[4].0 == "_mcc" && r[4].1.contains("Float(0.4)"), "volume: {:?}", r[4]);
    assert_eq!(atv.read().unwrap()[0].1["on"], json!(true), "asked again, it says it is awake");
    assert!(matches!(atv.act("tv", "media.tv", "key", &params(json!({"key": "mute"}))), Err(Error::Unsupported(_))));
    assert!(atv.act("tv", "media.tv", "launch_app", &params(json!({"app": "Nope"}))).is_err());
    // Still one link: verified once.
    assert_eq!(testing::subscribed().iter().filter(|u| u.starts_with("tcp://")).count(), 3, "two pairings and one link");
}

/// Asleep, and an Apple TV that drives no volume: no volume shown; its sleep told by an event.
#[test]
fn asleep_and_without_volume() {
    testing::reset();
    let mut t = Tv::new("1111", 2);
    t.volume = None;
    let tv = Rc::new(t);
    bench(vec![("10.0.0.41:49153", tv.clone())]);
    let (config, secret) = paired("10.0.0.41:49153", "1111");
    let atv: AppleTv = testing::open(config, Some(secret));
    let s = atv.read().unwrap()[0].1.clone();
    assert_eq!(s["on"], json!(true));
    assert!(s.get("volume").is_none(), "{s:?}");
    assert!(matches!(atv.act("tv", "media.tv", "set", &params(json!({"volume": 10}))), Err(Error::Unsupported(_))));
    let asleep = Rc::new(Tv { state: 1, ..Tv::new("1111", 2) });
    asleep.known.borrow_mut().extend(tv.known.borrow().iter().cloned());
    bench(vec![("10.0.0.41:49153", asleep)]);
    atv.close();
    assert_eq!(atv.read().unwrap()[0].1["on"], json!(false));
}

/// The Apple TV forgot Breezone (removed in its settings): told, to add it again.
#[test]
fn forgotten_by_the_apple_tv() {
    testing::reset();
    let tv = Rc::new(Tv::new("2222", 3));
    bench(vec![("10.0.0.42:49153", tv.clone())]);
    let (config, secret) = paired("10.0.0.42:49153", "2222");
    tv.known.borrow_mut().clear();
    let atv: AppleTv = testing::open(config, Some(secret));
    match atv.read() {
        Err(Error::Invalid(m)) => assert!(m.contains("add it again"), "{m}"),
        other => panic!("{other:?}"),
    }
    assert!(AppleTv::open(json!({"host": "10.0.0.42:49153"}), None).is_err(), "not paired");
    assert!(AppleTv::open(json!({"host": "10.0.0.42"}), Some(json!({}))).is_err(), "no port");
    assert!(AppleTv::pair("finish", json!({"host": "10.0.0.42:49153", "code": "12a4"})).is_err());
}

/// Its port changed after a restart: heard in its announces, the link opened again there.
#[test]
fn follows_its_port() {
    testing::reset();
    let tv = Rc::new(Tv::new("3333", 4));
    bench(vec![("10.0.0.43:49153", tv.clone())]);
    let (config, secret) = paired("10.0.0.43:49153", "3333");
    let atv: AppleTv = testing::open(config, Some(secret));
    atv.read().unwrap();
    let announces = testing::subscribed().iter().position(|u| u.starts_with("mdns://")).expect("its announces heard") as u32 + 1;
    let moved = Rc::new(Tv::new("3333", 4));
    moved.known.borrow_mut().extend(tv.known.borrow().iter().cloned());
    bench(vec![("10.0.0.43:49160", moved.clone())]);
    let heard = host::Announced { name: "Salon".into(), ip: "10.0.0.43".parse().unwrap(), port: 49160, txt: [("rpmd".to_string(), "AppleTV11,1".to_string())].into() };
    atv.on_message(announces, &host::announce_json(&heard)).unwrap();
    let other = host::Announced { ip: "10.0.0.99".parse().unwrap(), port: 1, ..heard.clone() };
    atv.on_message(announces, &host::announce_json(&other)).unwrap();
    assert_eq!(atv.read().unwrap()[0].1["on"], json!(true));
    assert!(moved.requests().contains(&"FetchAttentionState".to_string()));
}

#[test]
fn identify_from_its_announce() {
    let a = |model: &str, flags: &str| json!({"service": SERVICE, "name": "Salon", "port": 49153, "txt": {"rpmd": model, "rpfl": flags}});
    let found = AppleTv::identify("10.0.0.40", Some(&a("AppleTV11,1", "0x36782"))).unwrap();
    assert_eq!(found.model, "Apple TV 4K (2e génération)");
    assert_eq!(found.host.as_deref(), Some("10.0.0.40:49153"));
    assert!(!found.unsupported);
    assert!(AppleTv::identify("10.0.0.40", Some(&a("AppleTV6,2", "0x627B6"))).unwrap().unsupported, "access limited to the home");
    assert!(AppleTv::identify("10.0.0.41", Some(&a("AudioAccessory5,1", "0x62792"))).is_none(), "a HomePod");
    assert!(AppleTv::identify("10.0.0.40", None).is_none());
}

/// Two homes, two Apple TVs: each source verifies with its own keys and talks to its own Apple
/// TV only; the keys of one do not open the other; nothing of a pairing in the diagnostic.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    let a = Rc::new(Tv::new("1001", 5));
    let b = Rc::new(Tv::new("2002", 6));
    bench(vec![("10.0.1.40:49153", a.clone()), ("10.0.2.40:49153", b.clone())]);
    let (ca, sa) = paired("10.0.1.40:49153", "1001");
    let (cb, sb) = paired("10.0.2.40:49153", "2002");
    let atv_a: AppleTv = testing::open(ca, Some(sa.clone()));
    let atv_b: AppleTv = testing::open(cb.clone(), Some(sb));
    atv_a.read().unwrap();
    atv_b.read().unwrap();
    atv_a.act("tv", "media.tv", "key", &params(json!({"key": "home"}))).unwrap();
    assert!(a.requests().iter().filter(|r| *r == "_hidC").count() == 2 && !b.requests().iter().any(|r| r == "_hidC"), "the key went to A only");
    assert_eq!(a.known.borrow().len(), 1);
    assert_eq!(b.known.borrow().len(), 1);
    assert_ne!(a.known.borrow()[0].0, b.known.borrow()[0].0, "a pairing of its own on each");
    // A's keys at B's address: refused.
    let mixed: AppleTv = testing::open(cb, Some(sa.clone()));
    assert!(matches!(mixed.read(), Err(Error::Invalid(_))));
    let diag = atv_a.diagnostic().unwrap().to_string();
    for secret in ["client_ltsk", "atv_ltpk"] {
        assert!(!diag.contains(sa[secret].as_str().unwrap()), "{diag}");
    }
    assert!(!diag.contains("10.0.2.40"));
}
