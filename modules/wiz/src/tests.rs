use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// A WiZ device on the bench: its configuration, its pilot, and what it was told.
#[derive(Clone)]
struct Bulb {
    system: Value,
    model: Value,
    pilot: Value,
    power_mw: Option<f64>,
    set: Vec<Value>,
}

fn color_bulb(mac: &str) -> Bulb {
    Bulb {
        system: json!({"mac": mac, "moduleName": "ESP01_SHRGB1C_31", "fwVersion": "1.25.0"}),
        model: json!({"cctRange": [2200, 2700, 6500, 6500]}),
        pilot: json!({"mac": mac, "state": true, "sceneId": 0, "temp": 3000, "dimming": 60}),
        power_mw: None,
        set: vec![],
    }
}

type Bench = Rc<RefCell<HashMap<String, Bulb>>>;

fn bench(bulbs: Vec<(&str, Bulb)>) -> Bench {
    testing::reset();
    let all: Bench = Rc::new(RefCell::new(bulbs.into_iter().map(|(h, b)| (h.to_string(), b)).collect()));
    let seen = all.clone();
    testing::answer_sent(move |sub, data| {
        let url = testing::subscribed()[sub as usize - 1].clone();
        let at = url.trim_start_matches("udp://").trim_end_matches(":38899").to_string();
        let mut all = seen.borrow_mut();
        let Some(b) = all.get_mut(&at) else { return vec![] };
        let ask: Value = serde_json::from_slice(data).unwrap();
        let method = ask["method"].as_str().unwrap().to_string();
        let result = match method.as_str() {
            "getSystemConfig" => b.system.clone(),
            "getModelConfig" if b.model.is_null() => return vec![json!({"method": method, "error": {"code": -32601, "message": "Method not found"}}).to_string().into_bytes()],
            "getModelConfig" => b.model.clone(),
            "getPilot" => b.pilot.clone(),
            "getPower" => match b.power_mw {
                Some(p) => json!({"power": p}),
                None => return vec![json!({"method": method, "error": {"code": -32601, "message": "Method not found"}}).to_string().into_bytes()],
            },
            "setPilot" => {
                b.set.push(ask["params"].clone());
                json!({"success": true})
            }
            _ => return vec![],
        };
        vec![json!({"method": method, "env": "pro", "result": result}).to_string().into_bytes()]
    });
    all
}

fn source(host_: &str) -> Wiz {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn a_colour_bulb() {
    let all = bench(vec![("192.168.1.40", color_bulb("a8bb5000aa01"))]);
    let w = source("192.168.1.40");
    let d = w.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("wiz-a8bb5000aa01"));
    assert_eq!(d.firmware.as_deref(), Some("1.25.0"));
    let refs: Vec<&str> = d.devices.iter().map(|x| x.reference.as_str()).collect();
    assert_eq!(refs, ["light", "scene"]);
    let states = testing::check(&w, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 60, "color_temp": 3000, "mode": "white", "color_temp_min": 2200, "color_temp_max": 6500})));
    assert_eq!(states["scene"]["value"], json!(""));
    assert_eq!(states["scene"]["options"].as_array().unwrap().len(), SCENES.len());

    all.borrow_mut().get_mut("192.168.1.40").unwrap().pilot = json!({"state": true, "sceneId": 4, "r": 255, "g": 16, "b": 0, "dimming": 100});
    let states = testing::check(&w, MANIFEST);
    assert_eq!(states["light"]["color"], json!("#ff1000"));
    assert_eq!(states["light"]["mode"], json!("color"));
    assert_eq!(states["scene"]["value"], json!("Party"));

    w.act("light", "light", "set", &params(json!({"color": "#00ff80", "brightness": 40}))).unwrap();
    w.act("light", "light", "set", &params(json!({"color_temp": 9000}))).unwrap();
    w.act("light", "light", "set", &params(json!({"brightness": 3}))).unwrap();
    w.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    w.act("scene", "generic.select", "set", &params(json!({"value": "fireplace"}))).unwrap();
    let set = all.borrow()["192.168.1.40"].set.clone();
    assert_eq!(
        set,
        vec![
            json!({"dimming": 40, "state": true, "r": 0, "g": 255, "b": 128}),
            json!({"temp": 6500, "state": true}),
            json!({"dimming": 10, "state": true}),
            json!({"state": false}),
            json!({"sceneId": 5, "state": true}),
        ]
    );
    assert!(testing::changed_count() >= 5);
    assert!(matches!(w.act("scene", "generic.select", "set", &params(json!({"value": "Disco"}))), Err(Error::Invalid(_))));
}

#[test]
fn a_plug_with_its_power_and_a_white_bulb() {
    let mut plug = color_bulb("a8bb5000bb02");
    plug.system["moduleName"] = json!("ESP10_SOCKET_06");
    plug.model = Value::Null;
    plug.pilot = json!({"state": false});
    plug.power_mw = Some(12345.0);
    let mut white = color_bulb("a8bb5000cc03");
    white.system["moduleName"] = json!("ESP06_SHDW9_01");
    white.model = Value::Null;
    white.pilot = json!({"state": true, "dimming": 80, "sceneId": 0});
    let all = bench(vec![("10.0.0.2", plug), ("10.0.0.3", white)]);
    let p = source("10.0.0.2");
    assert_eq!(p.describe().unwrap().devices[0].traits, ["switch.relay@1", "energy.power@1"]);
    let states = testing::check(&p, MANIFEST);
    assert_eq!(states["plug"], params(json!({"on": false, "power": 12.345})));
    p.act("plug", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(all.borrow()["10.0.0.2"].set, vec![json!({"state": true})]);

    let w = source("10.0.0.3");
    let d = w.describe().unwrap();
    assert_eq!(d.devices.len(), 1, "a single white has no scene");
    let states = testing::check(&w, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 80})));
    // A colour asked of a white bulb changes nothing.
    assert!(w.act("light", "light", "set", &params(json!({"color": "#ff0000"}))).is_err());
}

#[test]
fn a_ceiling_fan() {
    let mut fan = color_bulb("a8bb5000dd04");
    fan.system["moduleName"] = json!("ESP03_FANDIMS_01");
    fan.model = json!({"fanSpeed": 6});
    fan.pilot = json!({"state": false, "dimming": 50, "fanState": 1, "fanSpeed": 3, "fanRevrs": 1});
    let all = bench(vec![("10.0.0.4", fan)]);
    let f = source("10.0.0.4");
    let states = testing::check(&f, MANIFEST);
    assert_eq!(states["fan"], params(json!({"on": true, "speed": 50, "direction": "reverse"})));
    assert_eq!(states["light"], params(json!({"on": false, "brightness": 50})));
    f.act("fan", "fan", "set", &params(json!({"speed": 100, "direction": "forward"}))).unwrap();
    f.act("fan", "fan", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(all.borrow()["10.0.0.4"].set, vec![json!({"fanSpeed": 6, "fanState": 1, "fanRevrs": 0}), json!({"fanState": 0})]);
}

#[test]
fn found_on_the_network() {
    let reply = json!({"method": "registration", "env": "pro", "result": {"mac": "A8BB5000EE05", "success": true}}).to_string();
    let hex: String = reply.bytes().map(|b| format!("{b:02x}")).collect();
    let found = Wiz::identify("10.0.0.5", Some(&json!({"udp": {"reply": hex}}))).unwrap();
    assert_eq!(found.device_id.as_deref(), Some("a8bb5000ee05"));
    assert!(Wiz::identify("10.0.0.5", None).is_none());
    // The hello of the manifest is the registration WiZ answers.
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let hello = manifest["discovery"]["udp"][0]["hello"].as_str().unwrap();
    let bytes: Vec<u8> = (0..hello.len() / 2).map(|i| u8::from_str_radix(&hello[i * 2..i * 2 + 2], 16).unwrap()).collect();
    assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap()["method"], json!("registration"));
}

#[test]
fn silent_or_replaced_device() {
    bench(vec![("10.0.0.6", color_bulb("a8bb5000ff06"))]);
    assert!(matches!(source("10.0.0.99").read(), Err(Error::Unreachable(_))));
    let moved: Wiz = testing::open(json!({"host": "10.0.0.6", "device_id": "a8:bb:50:00:00:01"}), None);
    assert!(matches!(moved.describe(), Err(Error::Unreachable(m)) if m.contains("another WiZ")));
}

#[test]
fn nothing_of_another_installation_shows() {
    let all = bench(vec![("10.0.1.1", color_bulb("a8bb50000001")), ("10.0.2.1", color_bulb("a8bb50000002"))]);
    let mine = source("10.0.1.1");
    assert_eq!(mine.describe().unwrap().identity.as_deref(), Some("wiz-a8bb50000001"));
    mine.read().unwrap();
    mine.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    assert!(testing::subscribed().iter().all(|u| u.contains("10.0.1.1")), "{:?}", testing::subscribed());
    assert!(all.borrow()["10.0.2.1"].set.is_empty());
}
