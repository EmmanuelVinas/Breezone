use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// A LIFX device on the bench.
#[derive(Clone)]
struct Bulb {
    mac: [u8; 6],
    product: u32,
    label: &'static str,
    hsbk: Hsbk,
    on: bool,
    relays: Vec<bool>,
    told: Vec<(u16, Vec<u8>)>,
}

fn bulb(mac: u8, product: u32, label: &'static str) -> Bulb {
    Bulb { mac: [0xd0, 0x73, 0xd5, 0, 0, mac], product, label, hsbk: Hsbk { hue: 0, saturation: 0, brightness: 32768, kelvin: 3500 }, on: true, relays: vec![], told: vec![] }
}

type Bench = Rc<RefCell<HashMap<String, Bulb>>>;

/// What a device answers: the header of the question, its MAC, a payload.
fn reply(ask: &Packet, mac: [u8; 6], kind: u16, payload: &[u8]) -> Vec<u8> {
    let mut m = message(kind, ask.sequence, false, false, payload);
    m[2..4].copy_from_slice(&(1024u16 | 1 << 12).to_le_bytes());
    m[4..8].copy_from_slice(&ask.source.to_le_bytes());
    m[8..14].copy_from_slice(&mac);
    m
}

fn bench(bulbs: Vec<(&str, Bulb)>) -> Bench {
    testing::reset();
    let all: Bench = Rc::new(RefCell::new(bulbs.into_iter().map(|(h, b)| (h.to_string(), b)).collect()));
    let seen = all.clone();
    testing::answer_sent(move |sub, data| {
        let url = testing::subscribed()[sub as usize - 1].clone();
        let at = url.trim_start_matches("udp://").trim_end_matches(":56700").to_string();
        let mut all = seen.borrow_mut();
        let Some(b) = all.get_mut(&at) else { return vec![] };
        let ask = parse(data).unwrap();
        let p = &ask.payload;
        let relay = |b: &Bulb, i: u8| -> Option<Vec<u8>> {
            let on = *b.relays.get(i as usize)?;
            let mut r = vec![i];
            r.extend(if on { u16::MAX } else { 0 }.to_le_bytes());
            Some(r)
        };
        let answer = match ask.kind {
            GET_VERSION => {
                let mut r = 1u32.to_le_bytes().to_vec();
                r.extend(b.product.to_le_bytes());
                r.extend([0; 4]);
                Some((STATE_VERSION, r))
            }
            GET_LABEL => {
                let mut r = b.label.as_bytes().to_vec();
                r.resize(32, 0);
                Some((STATE_LABEL, r))
            }
            GET_HOST_FIRMWARE => {
                let mut r = vec![0u8; 16];
                r.extend(77u16.to_le_bytes());
                r.extend(3u16.to_le_bytes());
                Some((STATE_HOST_FIRMWARE, r))
            }
            LIGHT_GET if b.relays.is_empty() => {
                let mut r = b.hsbk.bytes().to_vec();
                r.extend([0, 0]);
                r.extend(if b.on { u16::MAX } else { 0 }.to_le_bytes());
                let mut l = b.label.as_bytes().to_vec();
                l.resize(32, 0);
                r.extend(l);
                r.extend([0; 8]);
                Some((LIGHT_STATE, r))
            }
            LIGHT_SET_COLOR => {
                b.hsbk = Hsbk::read(&p[1..]);
                b.told.push((ask.kind, p.clone()));
                Some((ACK, vec![]))
            }
            LIGHT_SET_POWER => {
                b.on = u16_at(p, 0) > 0;
                b.told.push((ask.kind, p.clone()));
                Some((ACK, vec![]))
            }
            GET_RPOWER => relay(b, p[0]).map(|r| (STATE_RPOWER, r)),
            SET_RPOWER => {
                b.relays[p[0] as usize] = u16_at(p, 1) > 0;
                b.told.push((ask.kind, p.clone()));
                Some((ACK, vec![]))
            }
            _ => None,
        };
        let (kind, payload) = answer.unwrap_or((STATE_UNHANDLED, ask.kind.to_le_bytes().to_vec()));
        // Noise first: what another client asked, then the answer.
        let mut other = ask.clone();
        other.source = 7;
        vec![reply(&other, b.mac, kind, &payload), reply(&ask, b.mac, kind, &payload)]
    });
    all
}

fn source(host_: &str) -> Lifx {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn colours_round_trip() {
    assert_eq!(hex_of(0.0, 1.0), "#ff0000");
    assert_eq!(hex_of(240.0, 0.5), "#8080ff");
    let (h, s) = hue_of("#00ff00").unwrap();
    assert_eq!((h.round(), s), (120.0, 1.0));
    assert!(hue_of("#zzz").is_none());
    assert_eq!(product(70).0, "LIFX Switch");
    assert!(product(51).3 == product(51).4, "a Mini White has one white");
}

#[test]
fn the_hello_of_the_manifest_is_get_service() {
    let m: Value = serde_json::from_str(MANIFEST).unwrap();
    let hex: String = message(GET_SERVICE, 0, false, false, &[]).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(m["discovery"]["udp"][0]["hello"], json!(hex));
}

#[test]
fn a_colour_bulb() {
    let all = bench(vec![("10.0.0.30", bulb(1, 27, "Salon"))]);
    let l = source("10.0.0.30");
    let d = l.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("lifx-d073d5000001"));
    assert_eq!(d.firmware.as_deref(), Some("3.77"));
    assert_eq!(d.devices[0].name, "Salon");
    let states = testing::check(&l, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 50, "color_temp_min": 1500, "color_temp_max": 9000, "mode": "white", "color_temp": 3500})));

    l.act("light", "light", "set", &params(json!({"color": "#ff0000", "brightness": 100}))).unwrap();
    let b = all.borrow()["10.0.0.30"].clone();
    assert_eq!(b.hsbk, Hsbk { hue: 0, saturation: 65535, brightness: 65535, kelvin: 3500 });
    assert_eq!(l.read().unwrap()[0].1["color"], json!("#ff0000"));

    l.act("light", "light", "set", &params(json!({"on": false, "color_temp": 12000, "transition_ms": 1000}))).unwrap();
    let b = all.borrow()["10.0.0.30"].clone();
    assert!(!b.on);
    assert_eq!((b.hsbk.kelvin, b.hsbk.saturation), (9000, 0));
    assert_eq!(u32_at(&b.told.last().unwrap().1, 2), 1000, "the fade");
}

#[test]
fn a_white_bulb_and_a_switch() {
    let mut switch = bulb(3, 70, "Entrée");
    switch.relays = vec![true, false];
    let all = bench(vec![("10.0.0.31", bulb(2, 51, "")), ("10.0.0.32", switch)]);
    let w = source("10.0.0.31");
    assert_eq!(w.describe().unwrap().devices[0].name, "LIFX Mini W");
    let states = testing::check(&w, MANIFEST);
    assert!(!states["light"].contains_key("color_temp_min"));
    assert!(matches!(w.act("light", "light", "set", &params(json!({"color": "#ff0000"}))), Err(Error::Unsupported(_))));

    let s = source("10.0.0.32");
    let refs: Vec<(String, String)> = s.describe().unwrap().devices.into_iter().map(|d| (d.reference, d.name)).collect();
    assert_eq!(refs, [("relay:0".to_string(), "Entrée 1".to_string()), ("relay:1".into(), "Entrée 2".into())]);
    let states = testing::check(&s, MANIFEST);
    assert_eq!((states["relay:0"]["on"].clone(), states["relay:1"]["on"].clone()), (json!(true), json!(false)));
    s.act("relay:1", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(all.borrow()["10.0.0.32"].relays, [true, true]);
    assert!(matches!(s.act("relay:3", "switch.relay", "set", &params(json!({"on": true}))), Err(Error::Unsupported(_))));
}

#[test]
fn found_on_the_network_and_silent_hosts() {
    bench(vec![("10.0.0.33", bulb(4, 27, "x"))]);
    let ask = parse(&message(GET_SERVICE, 0, false, false, &[])).unwrap();
    let mut service = vec![1u8];
    service.extend(56700u32.to_le_bytes());
    let hex: String = reply(&ask, [0xd0, 0x73, 0xd5, 0, 0, 4], STATE_SERVICE, &service).iter().map(|b| format!("{b:02x}")).collect();
    let found = Lifx::identify("10.0.0.33", Some(&json!({"udp": {"reply": hex}}))).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref()), ("LIFX (A19)", Some("d0:73:d5:00:00:04")));
    assert!(Lifx::identify("10.0.0.33", Some(&json!({"udp": {"reply": "00"}}))).is_none());
    assert!(matches!(source("10.0.0.99").describe(), Err(Error::Unreachable(_))));
    assert!(matches!(Lifx::open(json!({"host": "a b"}), None), Err(Error::Invalid(_))));
}

#[test]
fn two_installations_see_only_their_own_lights() {
    let all = bench(vec![("10.0.0.34", bulb(5, 27, "Maison A")), ("10.0.0.35", bulb(6, 27, "Maison B"))]);
    let a = source("10.0.0.34");
    let b = source("10.0.0.35");
    assert_eq!(a.describe().unwrap().devices[0].name, "Maison A");
    assert_eq!(b.describe().unwrap().devices[0].name, "Maison B");
    a.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    assert!(!all.borrow()["10.0.0.34"].on);
    assert!(all.borrow()["10.0.0.35"].on && all.borrow()["10.0.0.35"].told.is_empty());
}
