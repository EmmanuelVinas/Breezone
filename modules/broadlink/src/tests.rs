//! The Broadlink module on the testing bench, against devices played by the bench: each one
//! answers its hello, opens a session with its own key and decrypts what it is sent.

use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// A device played by the bench.
#[derive(Default)]
struct Dev {
    devtype: u16,
    mac: [u8; 6],
    name: String,
    locked: bool,
    /// Relay bits (a plug: bit 0, the SP3 night light: bit 1; a power strip: one per outlet).
    bits: u8,
    /// SP4B: its power in mW.
    power_mw: u32,
    /// RM4: (temperature × 100, humidity × 100), none without its cable.
    sensor: Option<(i32, u32)>,
    /// Codes it sent (IR/RF).
    sent: Vec<Vec<u8>>,
    /// Commands of a remote it was sent (3: learn, 0x19: sweep, 0x1e: stop sweeping…), in order.
    commands: Vec<u32>,
    /// The code the user pressed while it listens, given at the next check.
    pressed: Option<Vec<u8>>,
    /// The frequency it found, while it sweeps (in kHz); what it was told to listen on.
    frequency: Option<u32>,
    listen_on: Vec<u8>,
    key: Option<[u8; 16]>,
    /// The next command is refused as if the session had expired (-7).
    expire_next: bool,
    sessions: u32,
}

type Devs = Rc<RefCell<HashMap<String, Dev>>>;

fn reply(key: &[u8; 16], kind: u16, count: [u8; 2], err: i16, payload: &[u8]) -> Vec<u8> {
    let mut p = vec![0u8; 0x38];
    p[..8].copy_from_slice(&MAGIC);
    p[0x22..0x24].copy_from_slice(&err.to_le_bytes());
    p[0x26..0x28].copy_from_slice(&(kind + 0x3e8).to_le_bytes());
    p[0x28..0x2a].copy_from_slice(&count);
    if err == 0 {
        p.extend(encrypt(key, payload));
    }
    let c = checksum(&p);
    p[0x20..0x22].copy_from_slice(&c.to_le_bytes());
    p
}

fn hello_reply(d: &Dev) -> Vec<u8> {
    let mut r = vec![0u8; 0x80];
    r[0x34..0x36].copy_from_slice(&d.devtype.to_le_bytes());
    for (i, b) in d.mac.iter().rev().enumerate() {
        r[0x3a + i] = *b;
    }
    r[0x40..0x40 + d.name.len()].copy_from_slice(d.name.as_bytes());
    r[0x7f] = u8::from(d.locked);
    r
}

/// What a device answers to a command, by its family (or the error it answers).
fn answer(d: &mut Dev, family: Family, payload: &[u8]) -> std::result::Result<Vec<u8>, i16> {
    let mut out = vec![0u8; 16];
    match family {
        Family::Sp3 | Family::Sp2 => match payload[0] {
            1 => out[4] = d.bits,
            2 => d.bits = payload[4],
            _ => {}
        },
        Family::Sp4b => {
            let flag = payload[8];
            if flag == 2 {
                let st = sp4_state(Family::Sp4b, payload);
                if let Some(p) = st["pwr"].as_i64() {
                    d.bits = p as u8;
                }
            }
            let data = json!({"pwr": d.bits, "ntlight": 0, "power": d.power_mw, "volt": 230_000, "current": -1}).to_string().into_bytes();
            let mut p = vec![0u8; 14];
            p[10..14].copy_from_slice(&(data.len() as u32).to_le_bytes());
            p.extend(data);
            return Ok(p);
        }
        Family::Mp1 => match payload[0] {
            0x0a => out[0x0e] = d.bits,
            0x0d => d.bits = (d.bits & !payload[0x0d]) | payload[0x0e],
            _ => {}
        },
        Family::Rm4Mini | Family::Rm4Pro => {
            let code = u32::from_le_bytes([payload[2], payload[3], payload[4], payload[5]]);
            let len = u16::from_le_bytes([payload[0], payload[1]]) as usize;
            let data = payload[6..len + 2].to_vec();
            d.commands.push(code);
            let out: Vec<u8> = match code {
                0x24 => match d.sensor {
                    Some((t, h)) => vec![(t / 100) as u8, (t % 100) as u8, (h / 100) as u8, (h % 100) as u8],
                    None => vec![0, 0, 0, 0],
                },
                2 => {
                    d.sent.push(data);
                    vec![]
                }
                // No code yet: an error, the way the hardware says it.
                4 => d.pressed.take().ok_or(-10_i16)?,
                0x1a => match d.frequency {
                    Some(f) => [vec![1], f.to_le_bytes().to_vec()].concat(),
                    None => vec![0],
                },
                0x1b => {
                    d.listen_on = data;
                    vec![]
                }
                _ => vec![],
            };
            let mut p = ((out.len() + 4) as u16).to_le_bytes().to_vec();
            p.extend([0, 0, 0, 0]);
            p.extend(out);
            return Ok(p);
        }
        _ => {}
    }
    Ok(out)
}

/// The devices on the bench, by address.
fn devices(list: Vec<(&str, Dev)>) -> Devs {
    let devs: Devs = Rc::new(RefCell::new(list.into_iter().map(|(h, d)| (h.to_string(), d)).collect()));
    let seen = devs.clone();
    testing::answer_sent(move |sub, data| {
        let url = testing::subscribed()[sub as usize - 1].clone();
        let host_ = url.trim_start_matches("udp://").trim_end_matches(":80").to_string();
        let mut all = seen.borrow_mut();
        let Some(d) = all.get_mut(&host_) else { return vec![] };
        if !data.starts_with(&MAGIC) {
            return vec![hello_reply(d)];
        }
        let kind = u16::from_le_bytes([data[0x26], data[0x27]]);
        let count = [data[0x28], data[0x29]];
        assert_eq!(&data[0x2a..0x30], d.mac.iter().rev().copied().collect::<Vec<_>>().as_slice(), "its MAC in each message");
        if kind == 0x65 {
            let payload = decrypt(&KEY, &data[0x38..]);
            assert_eq!(&payload[0x30..0x36], b"Test 1");
            let key: [u8; 16] = std::array::from_fn(|i| ((i as u8 + 1) * 7) ^ d.mac[5]);
            d.key = Some(key);
            d.sessions += 1;
            let mut p = 0x1234_u32.to_le_bytes().to_vec();
            p.extend(key);
            return vec![reply(&KEY, kind, count, 0, &p)];
        }
        let Some(key) = d.key else { return vec![reply(&KEY, kind, count, -7, &[])] };
        if d.expire_next {
            d.expire_next = false;
            d.key = None;
            return vec![reply(&key, kind, count, -7, &[])];
        }
        assert_eq!(u32::from_le_bytes([data[0x30], data[0x31], data[0x32], data[0x33]]), 0x1234, "the id of the session");
        let payload = decrypt(&key, &data[0x38..]);
        let (family, _) = model(d.devtype).unwrap();
        match answer(d, family, &payload) {
            Ok(out) => vec![reply(&key, kind, count, 0, &out)],
            Err(code) => vec![reply(&key, kind, count, code, &[])],
        }
    });
    devs
}

fn dev(devtype: u16, last: u8, name: &str) -> Dev {
    Dev { devtype, mac: [0x34, 0xea, 0x34, 0x00, 0x00, last], name: name.into(), ..Dev::default() }
}

const CODES: &str = r#"{"version": 1, "minor_version": 1, "key": "broadlink_remote_34ea340000c1_codes",
  "data": {"tv": {"power": "JgAMAAECAwQFBgcICQoLDA==", "source": ["JgAEAAECAwQ=", "JgAEAAUGBwg="]}}}"#;

#[test]
fn the_hello_is_the_one_of_the_manifest() {
    let manifest: Value = breezone_module_sdk::serde_json::from_str(MANIFEST).unwrap();
    let hello_hex: String = hello().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(manifest["discovery"]["udp"][0]["hello"].as_str(), Some(hello_hex.as_str()));
    assert_eq!(hello()[0x26], 6);
}

#[test]
fn it_is_known_by_its_answer_to_the_hello() {
    let said = |d: &Dev| {
        let hex: String = hello_reply(d).iter().map(|b| format!("{b:02x}")).collect();
        Broadlink::identify("192.168.1.80", Some(&json!({"udp": {"port": 80, "reply": hex}}))).unwrap()
    };
    let found = said(&dev(0x520d, 0xc1, "Salon"));
    assert_eq!((found.model.as_str(), found.device_id.as_deref(), found.note.as_deref()), ("Broadlink RM4C mini", Some("34:ea:34:00:00:c1"), Some("« Salon »")));
    assert!(!found.unsupported);
    let locked = said(&Dev { locked: true, ..dev(0x7579, 0xc2, "") });
    assert!(locked.unsupported && locked.note.unwrap().contains("Verrouiller"));
    assert!(said(&dev(0xbeef, 0xc3, "")).unsupported, "a type not known yet");
    assert!(Broadlink::identify("192.168.1.80", None).is_none());
    assert!(Broadlink::identify("192.168.1.80", Some(&json!({"udp": {"port": 80, "reply": "zz"}}))).is_none());
}

#[test]
fn a_plug_is_read_and_switched_keeping_its_night_light() {
    testing::reset();
    let devs = devices(vec![("192.168.1.81", Dev { bits: 2, ..dev(0x2733, 0xa1, "Lampe") })]);
    let p: Broadlink = testing::open(json!({"host": "192.168.1.81", "device_id": "34:EA:34:00:00:A1"}), None);
    let d = p.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("Broadlink SP3", Some("34:ea:34:00:00:a1")));
    assert_eq!(d.devices.iter().map(|d| (d.reference.as_str(), d.name.as_str())).collect::<Vec<_>>(), [("plug", "Lampe")]);
    let states = testing::check(&p, MANIFEST);
    assert_eq!(states["plug"]["on"], json!(false));
    p.act("plug", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(devs.borrow()["192.168.1.81"].bits, 3, "on, the night light kept");
    assert_eq!(p.read().unwrap()[0].1["on"], json!(true));
    assert_eq!(devs.borrow()["192.168.1.81"].sessions, 1, "one session for all");
}

#[test]
fn a_plug_that_measures_tells_its_power() {
    testing::reset();
    devices(vec![("192.168.1.82", Dev { bits: 1, power_mw: 42_500, ..dev(0x618b, 0xa2, "") })]);
    let p: Broadlink = testing::open(json!({"host": "192.168.1.82"}), None);
    let d = p.describe().unwrap();
    assert_eq!(d.devices[0].name, "Broadlink SP4L-EU");
    assert_eq!(d.devices[0].traits, ["switch.relay@1", "energy.power@1"]);
    let states = testing::check(&p, MANIFEST);
    assert_eq!((states["plug"]["on"].clone(), states["plug"]["power"].clone()), (json!(true), json!(42.5)));
    p.act("plug", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(p.read().unwrap()[0].1["on"], json!(false));
}

#[test]
fn a_power_strip_has_four_outlets() {
    testing::reset();
    let devs = devices(vec![("192.168.1.83", Dev { bits: 0b0101, ..dev(0x4eb5, 0xa3, "Bureau") })]);
    let p: Broadlink = testing::open(json!({"host": "192.168.1.83"}), None);
    let d = p.describe().unwrap();
    assert_eq!(d.devices.len(), 4);
    assert_eq!(d.devices[1].name, "Bureau · prise 2");
    let states = testing::check(&p, MANIFEST);
    assert_eq!((1..=4).map(|n| states[&format!("outlet:{n}")]["on"].as_bool().unwrap()).collect::<Vec<_>>(), [true, false, true, false]);
    p.act("outlet:2", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    p.act("outlet:3", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(devs.borrow()["192.168.1.83"].bits, 0b0011);
    assert!(p.act("outlet:5", "switch.relay", "set", &params(json!({"on": true}))).is_err());
    assert!(p.act("plug", "switch.relay", "set", &params(json!({"on": true}))).is_err());
}

fn names(d: &Described) -> Vec<(&str, &str, &str)> {
    d.devices.iter().map(|d| (d.reference.as_str(), d.kind.as_str(), d.name.as_str())).collect()
}

fn press(r: &Broadlink, reference: &str, button: &str) -> Result<()> {
    r.act(reference, "remote.codes", "press", &params(json!({ "button": button })))
}

fn learner(r: &Broadlink, action: &str, p: Value) -> Result<()> {
    r.act("learner", "remote.learner", action, &params(p))
}

fn learning(r: &Broadlink) -> Value {
    r.read().unwrap().into_iter().find(|(k, _)| k == "learner").unwrap().1["learning"].clone()
}

#[test]
fn a_remote_sends_imported_codes_and_reads_its_sensor() {
    testing::reset();
    let devs = devices(vec![("192.168.1.84", Dev { sensor: Some((2150, 4870)), ..dev(0x520d, 0xc1, "Salon") })]);
    let r: Broadlink = testing::open(json!({"host": "192.168.1.84", "codes": CODES}), None);
    let d = r.describe().unwrap();
    assert_eq!(names(&d), [("sensor", "environment.sensor", "Salon · ambiance"), ("learner", "remote.learner", "Salon"), ("remote:r1", "remote.codes", "tv")]);
    let states = testing::check(&r, MANIFEST);
    assert_eq!((states["sensor"]["temperature"].clone(), states["sensor"]["humidity"].clone()), (json!(21.5), json!(48.7)));
    assert_eq!(states["remote:r1"]["buttons"], json!(["power", "source"]));
    assert_eq!(states["learner"]["remotes"], json!(["tv"]));
    press(&r, "remote:r1", "power").unwrap();
    // A toggle: each press sends the next code.
    for _ in 0..3 {
        press(&r, "remote:r1", "source").unwrap();
    }
    let sent = devs.borrow()["192.168.1.84"].sent.clone();
    assert_eq!(sent[0], STANDARD.decode("JgAMAAECAwQFBgcICQoLDA==").unwrap());
    assert_eq!(sent[1..], [vec![0x26, 0, 4, 0, 1, 2, 3, 4], vec![0x26, 0, 4, 0, 5, 6, 7, 8], vec![0x26, 0, 4, 0, 1, 2, 3, 4]]);
    assert!(press(&r, "remote:r1", "mute").is_err());
    assert!(press(&r, "remote:r9", "power").is_err());
    // Imported once: a button deleted stays deleted while the form says the same.
    r.act("remote:r1", "remote.codes", "delete", &params(json!({"button": "power"}))).unwrap();
    let again: Broadlink = testing::open(json!({"host": "192.168.1.84", "codes": CODES}), None);
    assert_eq!(again.read().unwrap().into_iter().find(|(k, _)| k == "remote:r1").unwrap().1["buttons"], json!(["source"]));
}

#[test]
fn an_infrared_code_is_learned_tried_and_saved() {
    testing::reset();
    testing::set_now(1_000);
    let devs = devices(vec![("192.168.1.84", dev(0x520d, 0xc1, "Salon"))]);
    let r: Broadlink = testing::open(json!({"host": "192.168.1.84"}), None);
    assert_eq!(names(&r.describe().unwrap()), [("learner", "remote.learner", "Salon")], "nothing learned yet");
    assert!(learner(&r, "learn", json!({"remote": " ", "button": "Marche"})).is_err(), "a name is needed");
    assert!(learner(&r, "learn", json!({"remote": "Téléviseur", "button": "Marche", "radio": true})).is_err(), "an RM4 mini has no radio");
    learner(&r, "learn", json!({"remote": "Téléviseur", "button": "Marche"})).unwrap();
    assert_eq!(learning(&r), json!("listening"));
    learner(&r, "check", json!({})).unwrap();
    assert_eq!(learning(&r), json!("listening"), "nothing pressed yet");
    devs.borrow_mut().get_mut("192.168.1.84").unwrap().pressed = Some(vec![0x26, 0, 4, 0, 9, 9, 9, 9]);
    learner(&r, "check", json!({})).unwrap();
    let states = testing::check(&r, MANIFEST);
    assert_eq!((states["learner"]["learning"].clone(), states["learner"]["learning_button"].clone()), (json!("received"), json!("Marche")));
    learner(&r, "test", json!({})).unwrap();
    assert_eq!(devs.borrow()["192.168.1.84"].sent, [vec![0x26, 0, 4, 0, 9, 9, 9, 9]], "tried before it is kept");
    learner(&r, "save", json!({})).unwrap();
    assert_eq!(learning(&r), Value::Null);
    assert_eq!(names(&r.describe().unwrap())[1], ("remote:r1", "remote.codes", "Téléviseur"));
    // The second code of a toggle, on the same device whatever its case.
    assert!(learner(&r, "learn", json!({"remote": "téléviseur", "button": "Source", "toggle": true})).is_err(), "no first code");
    learner(&r, "learn", json!({"remote": "téléviseur", "button": "Marche", "toggle": true})).unwrap();
    devs.borrow_mut().get_mut("192.168.1.84").unwrap().pressed = Some(vec![0x26, 0, 4, 0, 8, 8, 8, 8]);
    learner(&r, "check", json!({})).unwrap();
    learner(&r, "save", json!({})).unwrap();
    assert_eq!(names(&r.describe().unwrap()).len(), 2, "still one device");
    press(&r, "remote:r1", "Marche").unwrap();
    press(&r, "remote:r1", "Marche").unwrap();
    assert_eq!(devs.borrow()["192.168.1.84"].sent[1..], [vec![0x26, 0, 4, 0, 9, 9, 9, 9], vec![0x26, 0, 4, 0, 8, 8, 8, 8]]);
    assert!(learner(&r, "save", json!({})).is_err(), "nothing left to save");
}

#[test]
fn a_radio_code_is_learned_once_its_frequency_is_found() {
    testing::reset();
    testing::set_now(1_000);
    let devs = devices(vec![("192.168.1.89", dev(0x520b, 0xc9, "Garage"))]);
    let r: Broadlink = testing::open(json!({"host": "192.168.1.89"}), None);
    learner(&r, "learn", json!({"remote": "Portail", "button": "Ouvrir", "radio": true})).unwrap();
    assert_eq!(learning(&r), json!("sweeping"));
    learner(&r, "check", json!({})).unwrap();
    assert_eq!(learning(&r), json!("sweeping"));
    devs.borrow_mut().get_mut("192.168.1.89").unwrap().frequency = Some(433_920);
    learner(&r, "check", json!({})).unwrap();
    assert_eq!(learning(&r), json!("press"));
    assert_eq!(devs.borrow()["192.168.1.89"].listen_on, 433_920_u32.to_le_bytes(), "listens on the frequency found");
    devs.borrow_mut().get_mut("192.168.1.89").unwrap().pressed = Some(vec![0xb2, 0, 4, 0, 1, 1, 1, 1]);
    learner(&r, "check", json!({})).unwrap();
    assert_eq!(learning(&r), json!("received"));
    learner(&r, "save", json!({})).unwrap();
    press(&r, "remote:r1", "Ouvrir").unwrap();
    assert_eq!(devs.borrow()["192.168.1.89"].sent, [vec![0xb2, 0, 4, 0, 1, 1, 1, 1]]);
    // Stopped while it sweeps: told to stop.
    learner(&r, "learn", json!({"remote": "Portail", "button": "Fermer", "radio": true})).unwrap();
    learner(&r, "cancel", json!({})).unwrap();
    assert_eq!(devs.borrow()["192.168.1.89"].commands.last(), Some(&0x1e));
    assert_eq!(learning(&r), Value::Null);
}

#[test]
fn a_learning_without_a_code_fails_in_time() {
    testing::reset();
    testing::set_now(1_000);
    devices(vec![("192.168.1.84", dev(0x520d, 0xc1, "Salon"))]);
    let r: Broadlink = testing::open(json!({"host": "192.168.1.84"}), None);
    learner(&r, "learn", json!({"remote": "Ventilateur", "button": "Vitesse"})).unwrap();
    testing::set_now(1_000 + LEARN_S + 1);
    learner(&r, "check", json!({})).unwrap();
    assert_eq!(learning(&r), json!("failed"));
    assert!(learner(&r, "test", json!({})).is_err());
    // Left alone while it listens (the page closed): ended when the device stopped.
    learner(&r, "learn", json!({"remote": "Ventilateur", "button": "Vitesse"})).unwrap();
    testing::set_now(1_100 + 2 * LEARN_S);
    assert_eq!(learning(&r), Value::Null);
}

#[test]
fn buttons_are_renamed_and_deleted() {
    testing::reset();
    devices(vec![("192.168.1.84", dev(0x520d, 0xc1, "Salon"))]);
    let r: Broadlink = testing::open(json!({"host": "192.168.1.84", "codes": CODES}), None);
    let rename = |from: &str, to: &str| r.act("remote:r1", "remote.codes", "rename", &params(json!({"button": from, "to": to})));
    assert!(rename("power", "source").is_err(), "a name taken");
    assert!(rename("power", "").is_err());
    rename("power", "Marche").unwrap();
    assert_eq!(testing::check(&r, MANIFEST)["remote:r1"]["buttons"], json!(["Marche", "source"]));
    for b in ["Marche", "source"] {
        r.act("remote:r1", "remote.codes", "delete", &params(json!({"button": b}))).unwrap();
    }
    assert_eq!(names(&r.describe().unwrap()), [("learner", "remote.learner", "Salon")], "a device without buttons is gone");
}

#[test]
fn a_remote_without_its_sensor_cable_has_no_sensor() {
    testing::reset();
    devices(vec![("192.168.1.85", dev(0x520d, 0xc5, ""))]);
    let r: Broadlink = testing::open(json!({"host": "192.168.1.85"}), None);
    let d = r.describe().unwrap();
    assert_eq!(names(&d), [("learner", "remote.learner", "Broadlink RM4C mini")], "no sensor, nothing learned");
    assert_eq!(d.model, "Broadlink RM4C mini");
    assert_eq!(r.read().unwrap().len(), 1);
}

#[test]
fn a_forgotten_session_is_opened_again_once() {
    testing::reset();
    let devs = devices(vec![("192.168.1.86", Dev { bits: 1, ..dev(0x2733, 0xa6, "") })]);
    let p: Broadlink = testing::open(json!({"host": "192.168.1.86"}), None);
    p.read().unwrap();
    devs.borrow_mut().get_mut("192.168.1.86").unwrap().expire_next = true;
    assert_eq!(p.read().unwrap()[0].1["on"], json!(true));
    assert_eq!(devs.borrow()["192.168.1.86"].sessions, 2);
}

#[test]
fn what_cannot_be_driven_says_why() {
    testing::reset();
    devices(vec![("192.168.1.87", Dev { locked: true, ..dev(0x2733, 0xa7, "") }), ("192.168.1.88", dev(0xbeef, 0xa8, ""))]);
    let locked: Broadlink = testing::open(json!({"host": "192.168.1.87"}), None);
    assert!(matches!(locked.describe(), Err(Error::Unreachable(m)) if m.contains("unlock")));
    let unknown: Broadlink = testing::open(json!({"host": "192.168.1.88"}), None);
    assert!(matches!(unknown.describe(), Err(Error::Unsupported(m)) if m.contains("0xbeef")));
    let nobody: Broadlink = testing::open(json!({"host": "192.168.1.99"}), None);
    assert!(matches!(nobody.describe(), Err(Error::Unreachable(_))));
    assert!(Broadlink::open(json!({"host": "192.168.1.84", "codes": "{\"tv\": {\"power\": \"not base64!\"}}"}), None).is_err());
    assert!(Broadlink::open(json!({"host": "192.168.1.84", "codes": "[1, 2]"}), None).is_err());
    assert!(Broadlink::open(json!({"host": "http://x"}), None).is_err());
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    let devs = devices(vec![("192.168.1.84", dev(0x520d, 0xc1, "Salon")), ("10.0.0.84", dev(0x520d, 0xd1, "Leur salon"))]);
    let mine: Broadlink = testing::open(json!({"host": "192.168.1.84", "codes": CODES}), None);
    mine.describe().unwrap();
    press(&mine, "remote:r1", "power").unwrap();
    learner(&mine, "learn", json!({"remote": "tv", "button": "mute"})).unwrap();
    assert!(devs.borrow()["10.0.0.84"].sent.is_empty() && devs.borrow()["10.0.0.84"].sessions == 0, "nothing sent to the other remote");
    assert!(testing::subscribed().iter().all(|u| u == "udp://192.168.1.84:80"), "only its own address: {:?}", testing::subscribed());
    // Their source has a store of its own: neither my codes nor my learning.
    let my_store = testing::swap_store(Default::default());
    let theirs: Broadlink = testing::open(json!({"host": "10.0.0.84"}), None);
    assert_eq!(names(&theirs.describe().unwrap()), [("learner", "remote.learner", "Leur salon")]);
    assert_eq!(learning(&theirs), Value::Null);
    assert!(press(&theirs, "remote:r1", "power").is_err());
    assert!(learner(&theirs, "save", json!({})).is_err());
    testing::swap_store(my_store);
    let moved: Broadlink = testing::open(json!({"host": "10.0.0.84", "device_id": "34:ea:34:00:00:c1"}), None);
    assert!(matches!(moved.describe(), Err(Error::Invalid(m)) if m.contains("another Broadlink")));
}

#[test]
fn the_messages_are_framed_and_checked() {
    let codes = codes_of(r#"{"power": "JgAEAAECAwQ="}"#).unwrap();
    assert_eq!((codes[0].0.as_str(), codes[0].1.as_str()), ("Télécommande", "power"));
    assert!(codes_of("  ").unwrap().is_empty());
    assert_eq!(bcd(&[0x12, 0x34]), Some(1234));
    assert_eq!(bcd(&[0x1a]), None);
    let plain = b"0123456789abcdef0123";
    let sealed = encrypt(&KEY, plain);
    assert_eq!(sealed.len(), 32, "padded to 16");
    assert_eq!(&decrypt(&KEY, &sealed)[..20], plain);
    let mut answer = reply(&KEY, 0x6a, [1, 0x80], 0, b"x");
    assert!(whole(&answer));
    answer[0x40] ^= 1;
    assert!(!whole(&answer), "a damaged answer is dropped");
    let sp4 = sp4_message(Family::Sp4b, 2, &json!({"pwr": 1}));
    assert_eq!((u16::from_le_bytes([sp4[0], sp4[1]]), sp4[8], sp4[9]), (12 + 9, 2, 0x0b));
}
