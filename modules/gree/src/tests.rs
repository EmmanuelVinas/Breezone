use super::*;
use breezone_module_sdk::testing;
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const DEVICE_KEY: &[u8; 16] = b"St8Vw1Yz4Bc7Ef0H";

fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// A unit on the bench: it speaks one cipher, keeps its state and records the commands.
struct Unit {
    cipher: Cipher,
    mac: &'static str,
    state: Vec<(&'static str, i64)>,
    commands: Vec<Value>,
}

fn unit(cipher: Cipher, mac: &'static str, state: &[(&'static str, i64)]) -> Rc<RefCell<Unit>> {
    let u = Rc::new(RefCell::new(Unit { cipher, mac, state: state.to_vec(), commands: vec![] }));
    let me = u.clone();
    testing::answer_sent(move |_, data| {
        let mut u = me.borrow_mut();
        let m: Value = serde_json::from_slice(data).unwrap();
        let c = u.cipher;
        let reply = |key: &[u8], pack: Value| vec![envelope(c, key, "", &pack, false).unwrap().to_string().into_bytes()];
        if m["t"] == "scan" {
            return reply(generic(c), json!({"t": "dev", "cid": u.mac, "mac": u.mac, "name": "", "brand": "gree", "ver": "V1.2.1"}));
        }
        if m["i"] == 1 {
            // A unit of the other cipher does not understand the binding.
            let Some(p) = open_pack(c, generic(c), &m) else { return vec![] };
            if p["t"] != "bind" || p["mac"] != u.mac {
                return vec![];
            }
            return reply(generic(c), json!({"t": "bindok", "mac": u.mac, "key": std::str::from_utf8(DEVICE_KEY).unwrap(), "r": 200}));
        }
        let p = open_pack(c, DEVICE_KEY, &m).expect("encrypted with the device's key");
        if p["mac"] != u.mac {
            return vec![];
        }
        match p["t"].as_str() {
            Some("status") => {
                let cols: Vec<String> = p["cols"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect();
                let dat: Vec<Value> = cols.iter().map(|c| json!(u.state.iter().find(|(k, _)| k == c).map(|(_, v)| *v).unwrap_or(0))).collect();
                reply(DEVICE_KEY, json!({"t": "dat", "mac": u.mac, "r": 200, "cols": cols, "dat": dat}))
            }
            Some("cmd") => {
                u.commands.push(json!({"opt": p["opt"], "p": p["p"]}));
                reply(DEVICE_KEY, json!({"t": "res", "mac": u.mac, "r": 200, "opt": p["opt"], "p": p["p"]}))
            }
            other => panic!("unexpected {other:?}"),
        }
    });
    u
}

#[test]
fn the_ciphers() {
    // AES-128-GCM, test case 4 of its specification.
    let key = hex("feffe9928665731c6d6a8f9467308308");
    let iv: [u8; 12] = hex("cafebabefacedbaddecaf888").try_into().unwrap();
    let aad = hex("feedfacedeadbeeffeedfacedeadbeefabaddad2");
    let plain = hex("d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39");
    let (data, tag) = crypto::gcm_encrypt_with(&key, &iv, &aad, &plain).unwrap();
    assert_eq!(data, hex("42831ec2217774244b7221b784d0d49ce3aa212f2c02a4e035c17e2329aca12e21d514b25466931c7d8f6a5aac84aa051ba30b396a0aac973d58e091"));
    assert_eq!(tag.to_vec(), hex("5bc94fbc3221a5db94fae95ae7121a47"));
    assert_eq!(crypto::gcm_decrypt_with(&key, &iv, &aad, &data, &tag).unwrap(), plain);
    let mut bad = tag;
    bad[0] ^= 1;
    assert!(crypto::gcm_decrypt_with(&key, &iv, &aad, &data, &bad).is_none());

    // ECB with its padding, both ways; the pack of a scan answer read with the generic key.
    let pack = json!({"t": "dev", "mac": "f4911e000001"});
    for c in [Cipher::V1, Cipher::V2] {
        let m = envelope(c, generic(c), "", &pack, false).unwrap();
        assert_eq!(m.get("tag").is_some(), c == Cipher::V2);
        assert_eq!(scanned(&m), Some((pack.clone(), c)));
    }
    assert_eq!(crypto::ecb_encrypt(crypto::GENERIC_V1, b"{}").unwrap().len(), 16);
}

#[test]
fn a_unit_of_the_first_firmwares() {
    testing::reset();
    let u = unit(Cipher::V1, "f4911e000001", &[("Pow", 1), ("Mod", 4), ("SetTem", 22), ("TemSen", 61), ("WdSpd", 3)]);
    let g: Gree = testing::open(json!({"host": "10.0.0.90"}), None);
    let d = g.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("gree-f4911e000001"));
    let states = testing::check(&g, MANIFEST);
    assert_eq!(states["unit"], params(json!({"on": true, "mode": "heating", "setpoint": 22, "room_temp": 21, "speed": 60, "demand": true})));

    g.act("unit", "climate.zone", "set", &params(json!({"mode": "cooling", "setpoint": 19.6, "speed": 100}))).unwrap();
    g.act("unit", "climate.zone", "set", &params(json!({"mode": "stop"}))).unwrap();
    assert_eq!(u.borrow().commands, [json!({"opt": ["Mod", "Pow", "TemUn", "SetTem", "TemRec", "WdSpd"], "p": [1, 1, 0, 20, 0, 5]}), json!({"opt": ["Pow"], "p": [0]})]);
    assert!(g.act("unit", "climate.zone", "set", &State::new()).is_err());
    assert!(g.act("unit", "climate.zone", "set", &params(json!({"mode": "aux_heating"}))).is_err());
}

#[test]
fn a_newer_unit_binds_with_gcm() {
    testing::reset();
    let u = unit(Cipher::V2, "f4911e000002", &[("Pow", 0), ("Mod", 1), ("SetTem", 25), ("TemSen", 0)]);
    let g: Gree = testing::open(json!({"host": "10.0.0.91", "device_id": "F4:91:1E:00:00:02"}), None);
    let states = testing::check(&g, MANIFEST);
    assert_eq!(states["unit"], params(json!({"on": false, "mode": "stop", "setpoint": 25, "demand": false})));
    g.act("unit", "climate.zone", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(u.borrow().commands, [json!({"opt": ["Pow"], "p": [1]})]);
}

#[test]
fn found_by_the_network_search() {
    testing::reset();
    let answer =
        envelope(Cipher::V1, crypto::GENERIC_V1, "", &json!({"t": "dev", "cid": "f4911e00abcd", "mac": "f4911e00abcd", "brand": "tosot", "ver": "V2.0.0"}), false).unwrap();
    let reply: String = answer.to_string().bytes().map(|b| format!("{b:02x}")).collect();
    let f = Gree::identify("10.0.0.92", Some(&json!({"udp": {"reply": reply}}))).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref(), f.firmware.as_deref()), ("Gree (tosot)", Some("f4911e00abcd"), Some("V2.0.0")));
    let other: String = "{\"t\":\"pack\",\"pack\":\"bm90IGdyZWU=\"}".bytes().map(|b| format!("{b:02x}")).collect();
    assert!(Gree::identify("10.0.0.93", Some(&json!({"udp": {"reply": other}}))).is_none());
    assert_eq!(room_temperature(25), Some(25));
    assert_eq!(room_temperature(0), None);
}

/// Two homes, each with its unit: each source binds only with its own unit, at its own address,
/// and reads only its state.
#[test]
fn no_leak_between_installations() {
    testing::reset();
    unit(Cipher::V1, "aaaaaaaaaaaa", &[("Pow", 1), ("Mod", 1), ("SetTem", 21)]);
    let a: Gree = testing::open(json!({"host": "10.1.0.30", "device_id": "aaaaaaaaaaaa"}), None);
    assert_eq!(testing::check(&a, MANIFEST)["unit"]["setpoint"], json!(21));
    assert!(testing::subscribed().iter().all(|u| u == "udp://10.1.0.30:7000"));

    testing::reset();
    unit(Cipher::V2, "bbbbbbbbbbbb", &[("Pow", 0), ("Mod", 4), ("SetTem", 27)]);
    let b: Gree = testing::open(json!({"host": "10.2.0.30", "device_id": "bbbbbbbbbbbb"}), None);
    assert_eq!(testing::check(&b, MANIFEST)["unit"]["setpoint"], json!(27));
    assert_eq!(b.describe().unwrap().identity.as_deref(), Some("gree-bbbbbbbbbbbb"));
    assert!(testing::subscribed().iter().all(|u| u == "udp://10.2.0.30:7000"));
    // The unit of the second home refuses what is not sent with its own MAC.
    let wrong: Gree = testing::open(json!({"host": "10.2.0.30", "device_id": "aaaaaaaaaaaa"}), None);
    assert!(matches!(wrong.read(), Err(Error::Unreachable(_))));
}
