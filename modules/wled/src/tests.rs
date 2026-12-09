//! The WLED module on the testing bench, against a controller played by the bench.

use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// A controller at `host_`: RGBW with a white temperature (`lc` 7) unless `lc` says otherwise,
/// one or two segments. Returns what was posted to `/json/state`.
fn wled(host_: &str, mac: &str, lc: u64, segments: usize) -> Rc<RefCell<Vec<Value>>> {
    testing::answer_json(
        "GET",
        &format!("{host_}/json/info"),
        &json!({"ver": "0.15.0", "name": "Bandeau salon", "brand": "WLED", "product": "FOSS", "mac": mac, "arch": "esp32", "leds": {"count": 120, "lc": lc}, "wifi": {"signal": 80}}),
    );
    let seg = |id: i64, start: i64, stop: i64, name: &str| json!({"id": id, "start": start, "stop": stop, "n": name, "on": true, "bri": 128, "col": [[255, 160, 0, 0], [0, 0, 0, 0]], "fx": 2, "pal": 1, "cct": 255});
    let mut segs = vec![seg(0, 0, 60, "")];
    if segments > 1 {
        segs.push(seg(1, 60, 120, "Fenêtre"));
    }
    // An unused slot (stop = start) is not a segment.
    segs.push(json!({"id": 5, "start": 0, "stop": 0}));
    testing::answer_json("GET", &format!("{host_}/json/state"), &json!({"on": true, "bri": 255, "ps": 2, "mainseg": 0, "seg": segs}));
    testing::answer_json("GET", &format!("{host_}/json/eff"), &json!(["Solid", "Blink", "Breathe", "Wipe"]));
    testing::answer_json("GET", &format!("{host_}/json/pal"), &json!(["Default", "* Random Cycle", "Party"]));
    testing::answer_json("GET", &format!("{host_}/presets.json"), &json!({"0": {}, "1": {"n": "Soirée"}, "2": {"n": "Réveil", "on": true}, "3": {}}));
    let posted = Rc::new(RefCell::new(vec![]));
    let seen = posted.clone();
    testing::respond("POST", &format!("{host_}/json/state"), move |_, body| {
        seen.borrow_mut().push(breezone_module_sdk::serde_json::from_slice(body).unwrap());
        Answer { status: 200, headers: vec![], body: br#"{"success":true}"#.to_vec() }
    });
    posted
}

fn source(host_: &str) -> Wled {
    testing::open(json!({"host": host_}), None)
}

#[test]
fn a_strip_shows_its_light_effect_palette_and_preset() {
    testing::reset();
    wled("192.168.1.40", "a8032a1b2c3d", 7, 1);
    let w = source("192.168.1.40");
    let states = testing::check(&w, MANIFEST);
    let d = w.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref(), d.identity.as_deref()), ("WLED", Some("0.15.0"), Some("a8:03:2a:1b:2c:3d")));
    let refs: Vec<&str> = d.devices.iter().map(|x| x.reference.as_str()).collect();
    assert_eq!(refs, ["light", "effect", "palette", "preset"], "one segment: no light per segment");
    let light = &states["light"];
    assert_eq!((light["on"].clone(), light["brightness"].clone(), light["color"].clone(), light["mode"].clone()), (json!(true), json!(100), json!("#ffa000"), json!("color")));
    assert_eq!((light["color_temp"].clone(), light["color_temp_min"].clone()), (json!(6500), json!(2700)));
    assert_eq!((states["effect"]["value"].clone(), states["effect"]["options"][3].clone()), (json!("Breathe"), json!("Wipe")));
    assert_eq!(states["palette"]["value"], "* Random Cycle");
    assert_eq!((states["preset"]["value"].clone(), states["preset"]["options"].clone()), (json!("Réveil"), json!(["Soirée", "Réveil"])), "empty slots are not presets");
}

#[test]
fn each_segment_is_a_light_when_there_are_several() {
    testing::reset();
    wled("192.168.1.40", "a8032a1b2c3d", 1, 2);
    let w = source("192.168.1.40");
    let states = testing::check(&w, MANIFEST);
    let d = w.describe().unwrap();
    assert_eq!(d.devices.iter().find(|x| x.reference == "seg:1").map(|x| x.name.as_str()), Some("Fenêtre"));
    assert_eq!(d.devices.iter().find(|x| x.reference == "seg:0").map(|x| x.name.as_str()), Some("Bandeau salon · segment 1"));
    assert_eq!(states["seg:1"]["brightness"], json!(50));
    // RGB only: no white, no mode.
    assert!(states["light"].get("color_temp").is_none() && states["light"].get("mode").is_none());
}

#[test]
fn it_is_driven_like_a_light() {
    testing::reset();
    let posted = wled("192.168.1.40", "a8032a1b2c3d", 7, 2);
    let w = source("192.168.1.40");
    w.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    w.act("light", "light", "set", &params(json!({"brightness": 50, "transition_ms": 1500}))).unwrap();
    w.act("light", "light", "set", &params(json!({"color": "#00ff80"}))).unwrap();
    w.act("seg:1", "light", "set", &params(json!({"color_temp": 3000}))).unwrap();
    w.act("seg:1", "light", "set", &params(json!({"brightness": 0}))).unwrap();
    w.act("effect", "generic.select", "set", &params(json!({"value": "Blink"}))).unwrap();
    w.act("palette", "generic.select", "set", &params(json!({"value": "Party"}))).unwrap();
    w.act("preset", "generic.select", "set", &params(json!({"value": "Soirée"}))).unwrap();
    assert_eq!(
        *posted.borrow(),
        vec![
            json!({"on": false}),
            json!({"bri": 128, "on": true, "tt": 15}),
            json!({"on": true, "seg": [{"id": 0, "col": [[0, 255, 128, 0]]}]}),
            json!({"on": true, "seg": [{"id": 1, "cct": 3000, "col": [[0, 0, 0, 255]], "on": true}]}),
            json!({"seg": [{"id": 1, "on": false}]}),
            json!({"on": true, "seg": [{"id": 0, "fx": 1}]}),
            json!({"seg": [{"id": 0, "pal": 2}]}),
            json!({"ps": 1}),
        ]
    );
    assert!(w.act("light", "light", "set", &params(json!({"color": "rouge"}))).is_err());
    assert!(w.act("effect", "generic.select", "set", &params(json!({"value": "Inconnu"}))).is_err());
    assert!(w.act("seg:9x", "light", "set", &params(json!({"on": true}))).is_err());
}

#[test]
fn found_on_the_network_by_its_info() {
    testing::reset();
    wled("192.168.1.40", "a8032a1b2c3d", 7, 1);
    let f = Wled::identify("192.168.1.40", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref(), f.firmware.as_deref()), ("WLED « Bandeau salon »", Some("a8:03:2a:1b:2c:3d"), Some("0.15.0")));
    testing::answer_json("GET", "192.168.1.41/json/info", &json!({"brand": "Tasmota", "ver": "1", "leds": {}}));
    assert!(Wled::identify("192.168.1.41", None).is_none());
    assert!(Wled::identify("192.168.1.42", None).is_none(), "nothing answers");
    assert!(Wled::open(json!({"host": "a/b"}), None).is_err());
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    let mine_posted = wled("192.168.1.40", "a8032a1b2c3d", 7, 1);
    let theirs_posted = wled("10.0.0.40", "ffeeddccbbaa", 7, 1);
    let mine = source("192.168.1.40");
    mine.read().unwrap();
    mine.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(mine_posted.borrow().len(), 1);
    assert!(theirs_posted.borrow().is_empty(), "nothing sent to the other controller");
    assert!(testing::requests().iter().all(|r| r.contains("192.168.1.40")), "only its own address asked: {:?}", testing::requests());
    // A source kept for one controller refuses another one answering at its address.
    let moved: Wled = testing::open(json!({"host": "10.0.0.40", "device_id": "a8:03:2a:1b:2c:3d"}), None);
    assert!(matches!(moved.describe(), Err(Error::Invalid(m)) if m.contains("another WLED")));
}

#[test]
fn levels_and_colors_convert_both_ways() {
    assert_eq!((pct(255), pct(128), pct(1), pct(0)), (100, 50, 0, 0));
    assert_eq!((bri(100), bri(50), bri(1), bri(0)), (255, 128, 3, 1));
    assert_eq!((kelvin_of(0), kelvin_of(255), kelvin_of(4000)), (2700, 6500, 4000));
    assert_eq!(mac_of("A8:03:2A:1B:2C:3D").as_deref(), Some("a8:03:2a:1b:2c:3d"));
    assert_eq!(rgb_of("#0a0B0c"), Some([10, 11, 12]));
}
