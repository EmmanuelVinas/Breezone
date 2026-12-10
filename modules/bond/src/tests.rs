use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// A Bridge with a ceiling fan and its light, a shade and a fireplace, as the Bond API lists them.
fn bridge(at: &str, bond_id: &str) {
    let u = |p: &str| format!("http://{at}{p}");
    testing::answer_json("GET", &u("/v2/sys/version"), &json!({"bondid": bond_id, "model": "BD-1000", "fw_ver": "v3.10.2"}));
    testing::answer_json("GET", &u("/v2/devices"), &json!({"_": "7fc1e84b", "f1": {"_": "1"}, "s1": {"_": "2"}, "p1": {"_": "3"}}));
    testing::answer_json(
        "GET",
        &u("/v2/devices/f1"),
        &json!({"name": "Salon", "type": "CF", "actions": ["TurnOn", "TurnOff", "SetSpeed", "SetDirection", "TurnLightOn", "TurnLightOff", "SetBrightness"]}),
    );
    testing::answer_json("GET", &u("/v2/devices/f1/properties"), &json!({"max_speed": 6}));
    testing::answer_json("GET", &u("/v2/devices/f1/state"), &json!({"power": 1, "speed": 2, "direction": -1, "light": 1, "brightness": 40, "breeze": [0, 50, 50]}));
    testing::answer_json("GET", &u("/v2/devices/s1"), &json!({"name": "Store", "type": "MS", "actions": ["Open", "Close", "Hold", "SetPosition"]}));
    testing::answer_json("GET", &u("/v2/devices/s1/state"), &json!({"open": 1, "position": 30}));
    testing::answer_json("GET", &u("/v2/devices/p1"), &json!({"name": "Cheminée", "type": "FP", "actions": ["TurnOn", "TurnOff", "SetFlame"]}));
    testing::answer_json("GET", &u("/v2/devices/p1/state"), &json!({"power": 0, "flame": 50}));
}

fn source(at: &str, bond_id: &str) -> Bond {
    testing::open(json!({"host": at, "device_id": bond_id}), Some(json!("abc123")))
}

#[test]
fn the_devices_of_a_bridge() {
    testing::reset();
    bridge("10.0.0.80", "ZZBL12345");
    let b = source("10.0.0.80", "ZZBL12345");
    let d = b.describe().unwrap();
    let refs: Vec<&str> = d.devices.iter().map(|d| d.reference.as_str()).collect();
    assert_eq!(refs, ["power:p1", "fan:f1", "light:f1", "cover:s1"]);
    assert_eq!(d.devices[2].name, "Salon lumière");
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("Bond BD-1000", Some("bond-ZZBL12345")));
    let states = testing::check(&b, MANIFEST);
    assert_eq!(states["fan:f1"], params(json!({"on": true, "speed": 33, "direction": "reverse"})));
    assert_eq!(states["light:f1"], params(json!({"on": true, "brightness": 40})));
    assert_eq!(states["cover:s1"], params(json!({"position": 70, "stoppable": true})));
    assert_eq!(states["power:p1"], params(json!({"on": false})));
    assert!(testing::requests().iter().filter(|r| r.starts_with("GET")).all(|r| r.contains("10.0.0.80")));
}

#[test]
fn orders() {
    testing::reset();
    bridge("10.0.0.81", "ZZBL1");
    let sent = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    for (dev, action) in [
        ("f1", "SetSpeed"),
        ("f1", "TurnOff"),
        ("f1", "SetDirection"),
        ("f1", "SetBrightness"),
        ("f1", "TurnLightOff"),
        ("s1", "SetPosition"),
        ("s1", "Open"),
        ("s1", "Hold"),
        ("p1", "TurnOn"),
    ] {
        let sent = sent.clone();
        testing::respond("PUT", &format!("http://10.0.0.81/v2/devices/{dev}/actions/{action}"), move |headers, body| {
            assert!(headers.contains(&("BOND-Token", "abc123")));
            sent.borrow_mut().push(format!("{dev} {action} {}", String::from_utf8_lossy(body)));
            breezone_module_sdk::host::Answer { status: 204, headers: vec![], body: vec![] }
        });
    }
    let b = source("10.0.0.81", "ZZBL1");
    b.act("fan:f1", "fan", "set", &params(json!({"speed": 50}))).unwrap();
    b.act("fan:f1", "fan", "set", &params(json!({"on": false}))).unwrap();
    b.act("fan:f1", "fan", "set", &params(json!({"direction": "forward"}))).unwrap();
    b.act("light:f1", "light", "set", &params(json!({"brightness": 75}))).unwrap();
    b.act("light:f1", "light", "set", &params(json!({"on": false}))).unwrap();
    b.act("cover:s1", "cover.position", "set", &params(json!({"position": 25}))).unwrap();
    b.act("cover:s1", "cover.position", "set", &params(json!({"position": 100}))).unwrap();
    b.act("cover:s1", "cover.position", "stop", &State::new()).unwrap();
    b.act("power:p1", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(
        *sent.borrow(),
        [
            "f1 SetSpeed {\"argument\":3}",
            "f1 TurnOff {}",
            "f1 SetDirection {\"argument\":1}",
            "f1 SetBrightness {\"argument\":75}",
            "f1 TurnLightOff {}",
            "s1 SetPosition {\"argument\":75}",
            "s1 Open {}",
            "s1 Hold {}",
            "p1 TurnOn {}",
        ]
    );
    assert!(b.act("power:f1", "switch.relay", "set", &params(json!({"on": true}))).is_err());
    assert!(b.act("fan:zz", "fan", "set", &params(json!({"on": true}))).is_err());
}

#[test]
fn another_bridge_at_its_address() {
    testing::reset();
    bridge("10.0.0.82", "ZZBL-OTHER");
    assert!(matches!(source("10.0.0.82", "ZZBL-MINE").describe(), Err(Error::Unreachable(_))));
    testing::answer("GET", "http://10.0.0.82/v2/devices", 401, "{}");
    assert!(source("10.0.0.82", "ZZBL-OTHER").read().is_err());
    assert!(Bond::open(json!({"host": "10.0.0.82"}), None).is_err());
}

#[test]
fn pairing_and_search() {
    testing::reset();
    testing::answer_json("GET", "http://10.0.0.83/v2/token", &json!({"locked": 1}));
    match Bond::pair("link", json!({"host": "10.0.0.83", "lang": "en"})).unwrap() {
        Paired::Waiting(m) => assert!(m.contains("10 minutes"), "{m}"),
        _ => panic!("the token is locked"),
    }
    testing::answer_json("GET", "http://10.0.0.83/v2/token", &json!({"locked": 0, "token": "f00d1234"}));
    testing::answer_json("GET", "http://10.0.0.83/v2/sys/version", &json!({"bondid": "ZZBL9", "model": "BD-1000"}));
    testing::answer_json("GET", "http://10.0.0.83/v2/bridge", &json!({"name": "Bond du salon"}));
    match Bond::pair("link", json!({"host": "10.0.0.83"})).unwrap() {
        Paired::Done(p) => {
            assert_eq!((p.secret.as_str(), p.name.as_str()), ("f00d1234", "Bond du salon"));
            assert_eq!(serde_json::from_str::<Value>(&p.config).unwrap(), json!({"host": "10.0.0.83", "device_id": "ZZBL9"}));
        }
        _ => panic!("the token is open"),
    }
    let f = Bond::identify("10.0.0.83", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref()), ("Bond BD-1000", Some("ZZBL9")));
    assert!(Bond::identify("10.0.0.84", None).is_none());
}

/// Two homes, each with its Bridge and token: each source asks only its own Bridge, with its
/// own token, and gives only its own devices.
#[test]
fn no_leak_between_installations() {
    testing::reset();
    bridge("10.1.0.20", "HOMEA");
    bridge("10.2.0.20", "HOMEB");
    testing::answer_json("GET", "http://10.2.0.20/v2/devices", &json!({"x9": {}}));
    testing::answer_json("GET", "http://10.2.0.20/v2/devices/x9", &json!({"name": "Lampe B", "type": "LT", "actions": ["TurnOn", "TurnOff"]}));
    testing::answer_json("GET", "http://10.2.0.20/v2/devices/x9/state", &json!({"power": 1}));
    let a = source("10.1.0.20", "HOMEA");
    let b: Bond = testing::open(json!({"host": "10.2.0.20", "device_id": "HOMEB"}), Some(json!("tokenB")));
    let da = a.describe().unwrap();
    let db = b.describe().unwrap();
    assert_eq!(da.devices.len(), 4);
    assert_eq!(db.devices.iter().map(|d| d.reference.as_str()).collect::<Vec<_>>(), ["light:x9"]);
    let sb = testing::check(&b, MANIFEST);
    assert_eq!(sb.keys().collect::<Vec<_>>(), ["light:x9"]);
    assert_eq!(sb["light:x9"], params(json!({"on": true})));
    assert!(b.act("fan:f1", "fan", "set", &params(json!({"on": true}))).is_err());
}
