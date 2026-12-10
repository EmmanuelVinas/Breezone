use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// A state of 14 bytes: model, power, pattern, red, green, blue, warm, version, cool.
fn state(model: u8, on: bool, pattern: u8, (r, g, b): (u8, u8, u8), warm: u8, version: u8, cool: u8) -> Vec<u8> {
    message(&[0x81, model, if on { ON } else { OFF }, pattern, 0x01, 0x10, r, g, b, warm, version, cool, 0xF0])
}

fn source(at: &str) -> MagicHome {
    testing::open(json!({"host": at}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// The bytes written after the state questions.
fn written() -> Vec<Vec<u8>> {
    testing::exchanged().into_iter().map(|(_, b)| b).filter(|b| b[..3] != [0x81, 0x8A, 0x8B]).collect()
}

#[test]
fn messages_end_with_their_checksum() {
    assert_eq!(message(&[0x81, 0x8A, 0x8B]), [0x81, 0x8A, 0x8B, 0x96]);
    assert_eq!(power_message(true), [0x71, 0x23, 0x0F, 0xA3]);
    // A state the controller of warm and cool whites sent, from the library of Home Assistant.
    let raw = parse(&[0x81, 0x25, 0x23, 0x61, 0x21, 0x06, 0x38, 0x05, 0x06, 0xF9, 0x01, 0x00, 0x0F, 0x9D]).unwrap();
    assert_eq!((raw.model, raw.on, raw.warm, raw.version), (0x25, true, 0xF9, 1));
    assert!(parse(&[0x81, 0x25, 0x23, 0x61, 0x21, 0x06, 0x38, 0x05, 0x06, 0xF9, 0x01, 0x00, 0x0F, 0x9E]).is_err());
    assert!(parse(&[0x81, 0x25]).is_err());
}

#[test]
fn a_colour_controller() {
    testing::reset();
    testing::answer_exchange("10.0.0.60", state(0x33, true, 0x61, (128, 0, 64), 0, 9, 0));
    let s = source("10.0.0.60");
    let d = s.describe().unwrap();
    let refs: Vec<&str> = d.devices.iter().map(|d| d.reference.as_str()).collect();
    assert_eq!(refs, ["light", "effect"]);
    assert_eq!(d.firmware.as_deref(), Some("9"));
    let states = testing::check(&s, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 50, "color": "#ff007f", "mode": "color"})));
    assert_eq!(states["effect"]["value"], json!(""));
    assert_eq!(states["effect"]["options"].as_array().unwrap().len(), EFFECTS.len());

    // A colour keeps the brightness; the controller takes colours and whites together.
    s.act("light", "light", "set", &params(json!({"color": "#00ff00"}))).unwrap();
    assert_eq!(written(), [[power_message(true), message(&[0x31, 0, 128, 0, 0, 0x00, 0x0F])].concat()]);
}

#[test]
fn a_bulb_of_warm_and_cool_whites() {
    testing::reset();
    // Model 0x52 carries its whites on the red (warm) and green (cool) bytes.
    testing::answer_exchange("10.0.0.61", message(&[0x81, 0x52, 0x23, 0x61, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00]));
    let s = source("10.0.0.61");
    let states = testing::check(&s, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 100, "color_temp": 2700, "mode": "white", "color_temp_min": 2700, "color_temp_max": 6500})));
    assert_eq!(s.describe().unwrap().devices.len(), 1);

    s.act("light", "light", "set", &params(json!({"color_temp": 6500, "brightness": 50}))).unwrap();
    assert_eq!(written(), [[power_message(true), message(&[0x31, 0, 128, 0, 0, 0x00, 0x0F])].concat()]);
    assert!(matches!(s.act("light", "light", "set", &params(json!({"color": "#ff0000"}))), Err(Error::Unsupported(_))));
}

#[test]
fn a_bulb_of_colours_or_whites() {
    testing::reset();
    testing::answer_exchange("10.0.0.62", state(0x35, true, 0x61, (0, 0, 0), 64, 8, 191));
    let s = source("10.0.0.62");
    let states = testing::check(&s, MANIFEST);
    assert_eq!(states["light"]["mode"], json!("white"));
    assert_eq!(states["light"]["color_temp"], json!(5546));
    assert_eq!(states["light"]["brightness"], json!(100));

    // A colour alone (f0) in 9 bytes; the brightness alone keeps the temperature.
    s.act("light", "light", "set", &params(json!({"color": "#0000ff", "brightness": 20}))).unwrap();
    s.act("light", "light", "set", &params(json!({"brightness": 50}))).unwrap();
    let w = written();
    assert_eq!(w[0], [power_message(true), message(&[0x31, 0, 0, 51, 0, 0, 0xF0, 0x0F])].concat());
    let (warm, cool) = whites(5546, 128);
    assert_eq!(w[1], [power_message(true), message(&[0x31, 0, 0, 0, warm, cool, 0x0F, 0x0F])].concat());

    // The same bulb from firmware 10 on speaks another protocol.
    testing::reset();
    testing::answer_exchange("10.0.0.63", state(0x35, true, 0x61, (0, 0, 0), 64, 10, 191));
    assert!(matches!(source("10.0.0.63").describe(), Err(Error::Unsupported(_))));
}

#[test]
fn a_plug_and_the_effects() {
    testing::reset();
    testing::answer_exchange("10.0.0.64", state(0x97, false, 0x61, (0, 0, 0), 0, 1, 0));
    let plug = source("10.0.0.64");
    let d = plug.describe().unwrap();
    assert_eq!(d.devices.len(), 1);
    assert_eq!(d.devices[0].reference, "plug");
    let states = testing::check(&plug, MANIFEST);
    assert_eq!(states["plug"], params(json!({"on": false})));
    plug.act("plug", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(written(), [power_message(true)]);
    assert!(plug.act("light", "light", "set", &params(json!({"on": true}))).is_err());

    testing::reset();
    testing::answer_exchange("10.0.0.65", state(0x44, true, 0x26, (255, 0, 0), 0, 4, 0));
    let bulb = source("10.0.0.65");
    let states = testing::check(&bulb, MANIFEST);
    assert_eq!(states["effect"]["value"], json!("Fondu rouge"));
    bulb.act("effect", "generic.select", "set", &params(json!({"value": "Saut sept couleurs"}))).unwrap();
    bulb.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    let w = written();
    assert_eq!(w[0], [power_message(true), message(&[0x61, 0x38, 0x10, 0x0F])].concat());
    assert_eq!(w[1], power_message(false));
    assert!(bulb.act("effect", "generic.select", "set", &params(json!({"value": "Disco"}))).is_err());
}

#[test]
fn found_by_the_network_search() {
    testing::reset();
    let reply: String = "10.0.0.66,B4E842A1B2C3,AK001-ZJ2149".bytes().map(|b| format!("{b:02x}")).collect();
    let found = MagicHome::identify("10.0.0.66", Some(&json!({"udp": {"reply": reply}}))).unwrap();
    assert_eq!(found.device_id.as_deref(), Some("b4e842a1b2c3"));
    // Without the answer on UDP, the state tells the model.
    testing::answer_exchange("10.0.0.67", state(0x21, true, 0x61, (200, 0, 0), 0, 3, 0));
    assert_eq!(MagicHome::identify("10.0.0.67", None).unwrap().model, "Magic Home Ampoule blanche");
    testing::answer_exchange("10.0.0.68", b"HTTP/1.1 400\r\n\r\n".to_vec());
    assert!(MagicHome::identify("10.0.0.68", None).is_none());
}

/// Two homes, each with its own device: each source asks only its own address and sees only
/// its own state.
#[test]
fn no_leak_between_installations() {
    testing::reset();
    testing::answer_exchange("10.1.0.5", state(0x21, true, 0x61, (255, 0, 0), 0, 3, 0));
    testing::answer_exchange("10.2.0.5", state(0x21, false, 0x61, (26, 0, 0), 0, 3, 0));
    let a: MagicHome = testing::open(json!({"host": "10.1.0.5", "device_id": "aa:aa:aa:aa:aa:aa"}), None);
    let b: MagicHome = testing::open(json!({"host": "10.2.0.5", "device_id": "bb:bb:bb:bb:bb:bb"}), None);
    let sa = testing::check(&a, MANIFEST);
    let sb = testing::check(&b, MANIFEST);
    assert_eq!(sa["light"], params(json!({"on": true, "brightness": 100, "mode": "white"})));
    assert_eq!(sb["light"], params(json!({"on": false, "brightness": 10, "mode": "white"})));
    assert_eq!(a.describe().unwrap().identity.as_deref(), Some("magichome-aaaaaaaaaaaa"));
    assert_eq!(b.describe().unwrap().identity.as_deref(), Some("magichome-bbbbbbbbbbbb"));
    testing::reset();
    testing::answer_exchange("10.1.0.5", state(0x21, true, 0x61, (255, 0, 0), 0, 3, 0));
    testing::answer_exchange("10.2.0.5", state(0x21, false, 0x61, (26, 0, 0), 0, 3, 0));
    a.act("light", "light", "set", &params(json!({"brightness": 40}))).unwrap();
    assert!(testing::exchanged().iter().all(|(at, _)| at.contains("10.1.0.5")));
}
