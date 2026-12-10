use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
// Answers of real lights, from the tests of the `elgato` library (MIT).
const KEY_LIGHT: &str = include_str!("../testdata/info-key-light.json");
const STRIP: &str = include_str!("../testdata/info-light-strip.json");
const WHITE: &str = include_str!("../testdata/state-temperature.json");
const COLOUR: &str = include_str!("../testdata/state-color.json");

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn light(at: &str, info: &str, state: &str) {
    testing::answer("GET", &format!("http://{at}:9123/elgato/accessory-info"), 200, info.to_string());
    testing::answer("GET", &format!("http://{at}:9123/elgato/lights"), 200, state.to_string());
}

/// The bodies of the PUTs, recorded.
fn record(at: &str) -> std::rc::Rc<std::cell::RefCell<Vec<Value>>> {
    let sent = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    let s = sent.clone();
    testing::respond("PUT", &format!("http://{at}:9123/elgato/lights"), move |_, body| {
        s.borrow_mut().push(serde_json::from_slice(body).unwrap());
        breezone_module_sdk::host::Answer { status: 200, headers: vec![], body: b"{}".to_vec() }
    });
    sent
}

#[test]
fn colours() {
    assert_eq!(hex_of(0.0, 100.0), "#ff0000");
    assert_eq!(hex_of(240.0, 100.0), "#0000ff");
    assert_eq!(hex_of(120.0, 0.0), "#ffffff");
    assert_eq!(hue_of("#00ff00"), Some((120.0, 100.0)));
    assert_eq!(hue_of("#ff8080"), Some((0.0, 49.8)));
    assert_eq!(hue_of("red"), None);
}

#[test]
fn a_key_light() {
    testing::reset();
    light("10.0.0.100", KEY_LIGHT, WHITE);
    let sent = record("10.0.0.100");
    let e: Elgato = testing::open(json!({"host": "10.0.0.100"}), None);
    let d = e.describe().unwrap();
    assert_eq!((d.model.as_str(), d.devices[0].name.as_str(), d.identity.as_deref()), ("Elgato Key Light", "Frenck", Some("elgato-CN11A1A00001")));
    let states = testing::check(&e, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 21, "color_temp": 3370, "color_temp_min": 2910, "color_temp_max": 6990, "mode": "white"})));
    e.act("light", "light", "set", &params(json!({"color_temp": 5000, "brightness": 60}))).unwrap();
    e.act("light", "light", "set", &params(json!({"brightness": 0}))).unwrap();
    assert_eq!(*sent.borrow(), [json!({"numberOfLights": 1, "lights": [{"on": 1, "brightness": 60, "temperature": 200}]}), json!({"numberOfLights": 1, "lights": [{"on": 0}]})]);
    assert!(matches!(e.act("light", "light", "set", &params(json!({"color": "#ff0000"}))), Err(Error::Unsupported(_))));
}

#[test]
fn a_light_strip() {
    testing::reset();
    light("10.0.0.101", STRIP, COLOUR);
    let sent = record("10.0.0.101");
    let e: Elgato = testing::open(json!({"host": "10.0.0.101"}), None);
    assert_eq!(e.describe().unwrap().devices[0].name, "Elgato Light Strip");
    let states = testing::check(&e, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 50, "color": "#fff0f0", "mode": "color"})));
    e.act("light", "light", "set", &params(json!({"color": "#0000ff"}))).unwrap();
    assert_eq!(*sent.borrow(), [json!({"numberOfLights": 1, "lights": [{"on": 1, "hue": 240.0, "saturation": 100.0}]})]);
    assert!(e.act("light", "light", "set", &params(json!({"color_temp": 4000}))).is_err());
    assert!(e.act("light", "light", "set", &State::new()).is_err());
}

#[test]
fn found_and_replaced() {
    testing::reset();
    light("10.0.0.102", KEY_LIGHT, WHITE);
    let f = Elgato::identify("10.0.0.102", None).unwrap();
    assert_eq!((f.device_id.as_deref(), f.mac.as_deref()), (Some("CN11A1A00001"), Some("aabbccddeeff")));
    assert!(Elgato::identify("10.0.0.103", None).is_none());
    let other: Elgato = testing::open(json!({"host": "10.0.0.102", "device_id": "CN00000000"}), None);
    assert!(matches!(other.describe(), Err(Error::Unreachable(_))));
}

/// Two homes, each with its light: each source asks only its own light and gives only its state.
#[test]
fn no_leak_between_installations() {
    testing::reset();
    light("10.1.0.40", KEY_LIGHT, WHITE);
    light("10.2.0.40", STRIP, COLOUR);
    let a: Elgato = testing::open(json!({"host": "10.1.0.40", "device_id": "CN11A1A00001"}), None);
    let b: Elgato = testing::open(json!({"host": "10.2.0.40", "device_id": "EW52J1A00082"}), None);
    assert_eq!(testing::check(&a, MANIFEST)["light"]["mode"], json!("white"));
    assert_eq!(testing::check(&b, MANIFEST)["light"]["mode"], json!("color"));
    assert_eq!(b.describe().unwrap().identity.as_deref(), Some("elgato-EW52J1A00082"));
    let sent = record("10.1.0.40");
    a.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(sent.borrow().len(), 1);
    assert!(testing::requests().iter().filter(|r| r.starts_with("PUT")).all(|r| r.contains("10.1.0.40")));
}
