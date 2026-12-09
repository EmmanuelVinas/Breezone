//! The Android TV module on the testing bench, against a TV played by the bench (its pairing and
//! its remote, message by message).

use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// The first whole message of what was sent.
fn frame(sent: &[u8]) -> Vec<u8> {
    proto::take_frame(&mut sent.to_vec()).unwrap().unwrap()
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// Keys of 4 bytes: the bench gives them as the TV's and Breezone's.
fn keys() -> (RsaKey, RsaKey) {
    ((vec![0xCD; 4], vec![1, 0, 1]), (vec![0xAB; 4], vec![1, 0, 1]))
}

/// The field of the outermost message of a frame sent.
fn sent_fields() -> Vec<Vec<u32>> {
    testing::sent()
        .iter()
        .map(|(_, d)| {
            let frame = frame(d);
            proto::fields(&frame).unwrap().iter().map(|(f, _)| *f).collect()
        })
        .collect()
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = breezone_module_sdk::serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(m["id"], "androidtv");
    assert_eq!(m["pairing"], "code");
    assert_eq!(m["pairing_code"]["length"], 6);
    assert_eq!(m["discovery"]["mdns"][0]["service"], "_androidtvremote2._tcp");
}

#[test]
fn messages_go_through_in_pieces() {
    let m = Msg::new().int(1, 300).str(2, "atvremote").msg(3, Msg::new().bool(1, true));
    let mut stream = m.framed();
    stream.extend(Msg::new().int(1, 7).framed());
    // The first message in two pieces: nothing until it is whole.
    let mut buf = stream[..3].to_vec();
    assert_eq!(proto::take_frame(&mut buf), Ok(None));
    buf.extend_from_slice(&stream[3..]);
    let first = proto::take_frame(&mut buf).unwrap().unwrap();
    let f = proto::fields(&first).unwrap();
    assert_eq!((proto::int(&f, 1), proto::text(&f, 2).as_deref()), (Some(300), Some("atvremote")));
    assert_eq!(proto::int(&proto::sub(&f, 3).unwrap(), 1), Some(1));
    let second = proto::take_frame(&mut buf).unwrap().unwrap();
    assert_eq!(proto::int(&proto::fields(&second).unwrap(), 1), Some(7));
    assert!(buf.is_empty());
    assert!(proto::take_frame(&mut vec![0xff; 12]).is_err(), "a corrupt length");
}

#[test]
fn the_code_is_checked_by_its_first_byte() {
    let (tv, mine) = keys();
    // Worked out apart (Python's hashlib): SHA-256 of AB×4, 010001, CD×4, 010001, 1234.
    let secret = pairing_secret(&mine, &tv, "B51234").unwrap();
    assert_eq!(secret[..4], [0xb5, 0x37, 0x12, 0xc1]);
    assert!(pairing_secret(&mine, &tv, "A51234").is_none(), "a mistyped code");
    assert_eq!(pairing_code(" b5-12 34 ").as_deref(), Some("B51234"));
    assert!(pairing_code("B5123").is_none());
    assert!(pairing_code("G51234").is_none());
}

/// A TV that answers each message of the pairing, and accepts the secret of `code` only.
fn pairing_tv(code: &'static str) {
    let (tv, mine) = keys();
    testing::set_rsa_keys(tv.clone(), mine.clone());
    testing::answer_sent(move |_, data| {
        let mut buf = data.to_vec();
        let frame = proto::take_frame(&mut buf).unwrap().unwrap();
        let f = proto::fields(&frame).unwrap();
        let answer = |field: u32, status: u64| Msg::new().int(1, 2).int(2, status).msg(field, Msg::new()).framed();
        if proto::get(&f, 10).is_some() {
            vec![answer(11, 200)]
        } else if proto::get(&f, 20).is_some() {
            vec![answer(20, 200)]
        } else if proto::get(&f, 30).is_some() {
            vec![answer(31, 200)]
        } else if let Some(secret) = proto::sub(&f, 40).and_then(|s| proto::bytes(&s, 1).map(<[u8]>::to_vec)) {
            let right = pairing_secret(&mine, &tv, code).unwrap();
            vec![if secret == right { answer(41, 200) } else { answer(41, 402) }]
        } else {
            vec![]
        }
    });
}

#[test]
fn a_tv_pairs_with_the_code_it_shows() {
    testing::reset();
    pairing_tv("B51234");
    let input = |code: &str| json!({"host": "192.168.1.30", "code": code, "lang": "en", "device_id": "aa:bb"});
    assert!(matches!(AndroidTv::pair("start", input("")), Ok(Paired::Next)));
    assert_eq!(testing::subscribed(), vec!["tls://192.168.1.30:6467"]);
    assert_eq!(sent_fields(), vec![vec![1, 2, 10], vec![1, 2, 20], vec![1, 2, 30]], "request, options, configuration");
    // A mistyped code is told before anything is sent; the TV still waits.
    match AndroidTv::pair("finish", input("A51234")) {
        Err(Error::Invalid(m)) => assert_eq!(m, "This is not the code the TV shows."),
        other => panic!("{other:?}"),
    }
    assert_eq!(testing::sent().len(), 3);
    match AndroidTv::pair("finish", input("b51234")) {
        Ok(Paired::Done(s)) => {
            let secret: Value = breezone_module_sdk::serde_json::from_str(&s.secret).unwrap();
            assert!(secret["certificate"].as_str().unwrap().contains("BEGIN CERTIFICATE"));
            assert!(secret["key"].as_str().unwrap().contains("PRIVATE KEY"));
            assert_eq!(s.config, json!({"host": "192.168.1.30", "device_id": "aa:bb"}).to_string());
        }
        other => panic!("{other:?}"),
    }
    // Finished: a code alone no longer pairs.
    assert!(matches!(AndroidTv::pair("finish", input("B51234")), Err(Error::Invalid(_))));
}

#[test]
fn a_code_the_tv_refuses_is_said() {
    testing::reset();
    pairing_tv("B51234");
    // The TV's check fails (402) though the check byte matched: its own code was another one.
    let (tv, mine) = keys();
    testing::set_rsa_keys(tv, mine);
    assert!(matches!(AndroidTv::pair("start", json!({"host": "tv.local", "lang": "fr"})), Ok(Paired::Next)));
    testing::answer_sent(|_, _| vec![Msg::new().int(1, 2).int(2, 402).framed()]);
    match AndroidTv::pair("finish", json!({"host": "tv.local", "code": "B51234", "lang": "fr"})) {
        Err(Error::Invalid(m)) => assert_eq!(m, "Le téléviseur refuse ce code."),
        other => panic!("{other:?}"),
    }
}

fn source() -> AndroidTv {
    AndroidTv::open(json!({"host": "192.168.1.30", "device_id": "aa:bb"}), Some(json!({"certificate": "-----BEGIN CERTIFICATE-----\nx\n-----END CERTIFICATE-----\n", "key": "k"})))
        .unwrap()
}

/// The TV's first words on its remote: what it is, then « active »; then its state.
fn remote_tv(on: bool, level: u64, muted: bool, package: &str) {
    let info = Msg::new().str(1, "Smart TV Pro").str(2, "TCL");
    testing::incoming(1, Msg::new().msg(1, Msg::new().int(1, 0xffff).msg(2, info)).framed());
    testing::incoming(1, Msg::new().msg(2, Msg::new().int(1, 0xffff)).framed());
    let mut state = Msg::new().msg(40, Msg::new().bool(1, on)).framed();
    state.extend(Msg::new().msg(50, Msg::new().int(6, 100).int(7, level).bool(8, muted)).framed());
    state.extend(Msg::new().msg(20, Msg::new().msg(1, Msg::new().str(12, package))).framed());
    testing::incoming(1, state);
}

#[test]
fn the_remote_tells_the_state_and_answers_the_tv() {
    testing::reset();
    remote_tv(true, 23, false, "com.netflix.ninja");
    let tv = source();
    let described = tv.describe().unwrap();
    assert_eq!(described.model, "TCL Smart TV Pro");
    assert_eq!(described.identity.as_deref(), Some("aa:bb"));
    assert_eq!(testing::subscribed(), vec!["tls://192.168.1.30:6466"]);
    // Breezone answered « configure » with what both can do, then « active ».
    let first = frame(&testing::sent()[0].1);
    let f = proto::fields(&first).unwrap();
    assert_eq!(proto::int(&proto::sub(&f, 1).unwrap(), 1), Some(FEATURES));
    assert_eq!(sent_fields(), vec![vec![1], vec![2]]);
    // The state the TV sent between calls.
    tv.on_message(1, &host::receive(1, 100).unwrap()).unwrap();
    let state = &tv.read().unwrap()[0].1;
    assert_eq!(state["on"], true);
    assert_eq!(state["volume"], 23);
    assert_eq!(state["muted"], false);
    assert_eq!(state["app"], "Netflix");
    assert_eq!(state["model"], "TCL Smart TV Pro");
    // A ping is answered with its number.
    tv.on_message(1, &Msg::new().msg(8, Msg::new().int(1, 42)).framed()).unwrap();
    let last = frame(&testing::sent().last().unwrap().1);
    let f = proto::fields(&last).unwrap();
    assert_eq!(proto::int(&proto::sub(&f, 9).unwrap(), 1), Some(42));
}

#[test]
fn keys_volume_apps_and_power_go_to_the_tv() {
    testing::reset();
    remote_tv(true, 20, false, "com.google.android.youtube.tv");
    let tv = source();
    tv.describe().unwrap();
    tv.on_message(1, &host::receive(1, 100).unwrap()).unwrap();
    let before = testing::sent().len();
    let keys_sent = || -> Vec<u64> {
        testing::sent()[before..]
            .iter()
            .filter_map(|(_, d)| {
                let frame = frame(d);
                let f = proto::fields(&frame)?;
                proto::int(&proto::sub(&f, 10)?, 1)
            })
            .collect()
    };
    tv.act("tv", "media.tv", "key", &params(json!({"key": "ok"}))).unwrap();
    assert_eq!(keys_sent(), vec![23]);
    // 20 % to 23 %: three steps up.
    tv.act("tv", "media.tv", "set", &params(json!({"volume": 23}))).unwrap();
    assert_eq!(keys_sent(), vec![23, 24, 24, 24]);
    tv.act("tv", "media.tv", "set", &params(json!({"muted": true}))).unwrap();
    tv.act("tv", "media.tv", "set", &params(json!({"muted": true}))).unwrap();
    assert_eq!(keys_sent().last(), Some(&KEY_MUTE), "once only");
    assert_eq!(keys_sent().len(), 5);
    tv.act("tv", "media.tv", "launch_app", &params(json!({"app": "Netflix"}))).unwrap();
    let link = frame(&testing::sent().last().unwrap().1);
    let f = proto::fields(&link).unwrap();
    assert_eq!(proto::text(&proto::sub(&f, 90).unwrap(), 1).as_deref(), Some("netflix://"));
    assert!(tv.act("tv", "media.tv", "launch_app", &params(json!({"app": "Unknown"}))).is_err());
    // Off: the power key; off again: nothing more.
    tv.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    tv.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(keys_sent().iter().filter(|k| **k == KEY_POWER).count(), 1);
}

#[test]
fn a_tv_the_remote_no_longer_reaches_is_off() {
    testing::reset();
    // Nothing comes on the remote: deep standby.
    let tv = source();
    assert_eq!(tv.read().unwrap()[0].1["on"], false);
    match tv.act("tv", "media.tv", "set", &params(json!({"on": true}))) {
        Err(Error::Unreachable(m)) => assert!(m.contains("Screenless service")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_tv_is_found_by_its_announce() {
    let announced = json!({"service": "_androidtvremote2._tcp", "name": "TCL Smart TV", "port": 6466, "txt": {"bt": "AA:BB:CC:DD:EE:FF"}});
    let found = AndroidTv::identify("192.168.1.30", Some(&announced)).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref()), ("TCL Smart TV", Some("aa:bb:cc:dd:ee:ff")));
    assert!(AndroidTv::identify("192.168.1.30", None).is_none());
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    // Two TVs, one per installation, each paired with a certificate of its own.
    let open = |host_: &str, n: &str| {
        let secret = json!({"certificate": format!("-----BEGIN CERTIFICATE-----\n{n}\n-----END CERTIFICATE-----\n"), "key": n});
        AndroidTv::open(json!({"host": host_}), Some(secret)).unwrap()
    };
    remote_tv(true, 40, false, "com.netflix.ninja");
    let mine = open("192.168.1.30", "mine");
    mine.describe().unwrap();
    let theirs = open("10.0.0.30", "theirs");
    // What the other installation's TV says (subscription 2) never reaches this source.
    let _ = theirs.describe();
    mine.on_message(2, &Msg::new().msg(50, Msg::new().int(6, 100).int(7, 99)).framed()).unwrap();
    mine.on_message(1, &host::receive(1, 100).unwrap()).unwrap();
    assert_eq!(mine.read().unwrap()[0].1["volume"], 40);
    // Each source reaches its own TV only, with its own certificate.
    assert_eq!(testing::subscribed()[..2], ["tls://192.168.1.30:6466".to_string(), "tls://10.0.0.30:6466".to_string()]);
    assert!(testing::subscribed().iter().all(|u| u.ends_with(":6466")));
    assert_eq!((mine.certificate.contains("mine"), theirs.certificate.contains("mine")), (true, false));
    // Each pairing makes a certificate anew: none is shared between TVs.
    let (a, _) = host::tls_identity(CLIENT_NAME).unwrap();
    let (b, _) = host::tls_identity(CLIENT_NAME).unwrap();
    assert_ne!(a, b);
}
