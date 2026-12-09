//! The first generation (`gen1`), on the testing bench.

use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn shelly(host: &str) -> Shelly {
    testing::open(json!({"host": host}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// A first generation device at `host`: `/shelly`, `/settings`, `/status`; no RPC.
fn device_at(host: &str, kind: &str, mac: &str, settings: Value, status: Value) {
    testing::answer("GET", &format!("http://{host}/rpc/"), 404, "Not Found");
    testing::answer_json("GET", &format!("http://{host}/shelly"), &json!({"type": kind, "mac": mac, "auth": false, "fw": "20230913-114008/v1.14.0-gcb84623"}));
    testing::answer_json("GET", &format!("http://{host}/settings"), &settings);
    testing::answer_json("GET", &format!("http://{host}/status"), &status);
}

fn sent(path: &str) -> bool {
    testing::requests().iter().any(|r| r.ends_with(path))
}

#[test]
fn a_shelly_2_5_drives_two_relays_that_measure() {
    testing::reset();
    let status = json!({
        "relays": [{"ison": true, "has_timer": false}, {"ison": false, "has_timer": false}],
        "meters": [{"power": 41.5, "is_valid": true, "total": 600000}, {"power": 0.0, "is_valid": true, "total": 0}],
        "tmp": {"tC": 41.2}
    });
    device_at("192.168.1.50", "SHSW-25", "A4CF12F3AB01", json!({"mode": "relay"}), status);
    testing::answer_json("GET", "/relay/1?turn=on", &json!({"ison": true}));
    let s = shelly("192.168.1.50");
    let states = testing::check(&s, MANIFEST);
    let d = s.describe().unwrap();
    assert_eq!(d.model, "Shelly 2.5");
    assert_eq!((d.identity.as_deref(), d.firmware.as_deref()), (Some("shelly-a4cf12f3ab01"), Some("v1.14.0")));
    assert_eq!(d.devices.iter().map(|x| (x.reference.as_str(), x.name.as_str())).collect::<Vec<_>>(), vec![("relay:0", "2.5 relais 1"), ("relay:1", "2.5 relais 2")]);
    assert_eq!(d.devices[0].traits, vec!["switch.relay@1", "energy.power@1", "energy.meter@1"]);
    assert_eq!((states["relay:0"]["on"].clone(), states["relay:0"]["power"].clone()), (json!(true), json!(41.5)));
    assert_eq!(states["relay:0"]["energy_in"], json!(10.0), "600 000 watt-minutes");
    s.act("relay:1", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    assert!(sent("http://192.168.1.50/relay/1?turn=on"));
}

#[test]
fn a_shelly_2_5_in_roller_mode_is_a_shutter() {
    testing::reset();
    let status = json!({
        "relays": [{"ison": false}, {"ison": false}],
        "rollers": [{"state": "close", "power": 120.0, "current_pos": 35, "positioning": true}],
        "meters": [{"power": 120.0, "total": 10}, {"power": 0.0, "total": 0}]
    });
    device_at("192.168.1.51", "SHSW-25", "A4CF12F3AB02", json!({"mode": "roller"}), status);
    testing::answer_json("GET", "/roller/0", &json!({"state": "stop"}));
    let s = shelly("192.168.1.51");
    let states = testing::check(&s, MANIFEST);
    let d = s.describe().unwrap();
    assert_eq!(d.devices.len(), 1, "no relay in roller mode: {:?}", d.devices);
    assert_eq!((d.devices[0].reference.as_str(), d.devices[0].kind.as_str()), ("roller:0", "cover.position"));
    assert_eq!((states["roller:0"]["position"].clone(), states["roller:0"]["moving"].clone()), (json!(35), json!("closing")));
    s.act("roller:0", "cover.position", "set", &params(json!({"position": 60}))).unwrap();
    s.act("roller:0", "cover.position", "set", &params(json!({"position": 100}))).unwrap();
    s.act("roller:0", "cover.position", "stop", &State::new()).unwrap();
    assert!(sent("/roller/0?go=to_pos&roller_pos=60") && sent("/roller/0?go=open") && sent("/roller/0?go=stop"));
    // Not calibrated: no position rather than a wrong one.
    let raw = json!({"rollers": [{"state": "stop", "current_pos": -1}]});
    let states = gen1::states_of("SHSW-25", raw.as_object().unwrap());
    assert!(!states[0].1.contains_key("position"));
}

#[test]
fn a_3em_is_one_three_phase_meter_and_an_em_has_two_channels() {
    testing::reset();
    let status = json!({
        "relays": [{"ison": true}],
        "emeters": [
            {"power": 1200.5, "voltage": 231.2, "current": 5.3, "total": 1000000.0, "total_returned": 2000.0, "is_valid": true},
            {"power": 300.0, "voltage": 230.1, "current": 1.4, "total": 500000.0, "total_returned": 0.0, "is_valid": true},
            {"power": -150.0, "voltage": 229.8, "current": 0.7, "total": 250000.0, "total_returned": 98000.0, "is_valid": true}
        ]
    });
    device_at("192.168.1.52", "SHEM-3", "A4CF12F3AB03", json!({}), status);
    let s = shelly("192.168.1.52");
    let states = testing::check(&s, MANIFEST);
    let d = s.describe().unwrap();
    assert_eq!(d.devices.iter().map(|x| x.reference.as_str()).collect::<Vec<_>>(), vec!["relay:0", "emeters"]);
    let m = &states["emeters"];
    assert_eq!((m["power"].clone(), m["power_c"].clone(), m["current"].clone()), (json!(1350.5), json!(-150.0), json!(7.4)));
    assert_eq!((m["energy_in"].clone(), m["energy_out"].clone()), (json!(1750.0), json!(100.0)));
    let em = json!({"emeters": [{"power": 80.0, "voltage": 230.0, "total": 1500.0, "total_returned": 0.0}, {"power": -900.0, "voltage": 230.0, "total": 10.0, "total_returned": 4000.0}]});
    let em = em.as_object().unwrap();
    let devices = gen1::devices_of("SHEM", "Shelly EM", &json!({}), em);
    assert_eq!(devices.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["EM voie 1", "EM voie 2"]);
    let states = gen1::states_of("SHEM", em);
    assert_eq!((states[1].1["power"].clone(), states[1].1["energy_out"].clone()), (json!(-900.0), json!(4.0)));
}

#[test]
fn dimmers_and_bulbs_are_lights() {
    testing::reset();
    device_at(
        "192.168.1.53",
        "SHBDUO-1",
        "A4CF12F3AB04",
        json!({"mode": "white"}),
        json!({"lights": [{"ison": true, "brightness": 60, "temp": 3200}], "meters": [{"power": 6.1, "total": 120}]}),
    );
    testing::answer_json("GET", "/light/0", &json!({"ison": true}));
    let duo = shelly("192.168.1.53");
    let states = testing::check(&duo, MANIFEST);
    let s = &states["light:0"];
    assert_eq!((s["on"].clone(), s["brightness"].clone(), s["color_temp"].clone(), s["color_temp_min"].clone()), (json!(true), json!(60), json!(3200), json!(2700)));
    duo.act("light:0", "light", "set", &params(json!({"brightness": 30, "color_temp": 9000}))).unwrap();
    assert!(sent("/light/0?temp=6500&brightness=30"), "{:?}", testing::requests());
    // An RGBW2 in colour mode: the colour, and its gain as brightness.
    let rgbw = json!({"lights": [{"ison": true, "mode": "color", "red": 255, "green": 128, "blue": 0, "gain": 70}]});
    let states = gen1::states_of("SHRGBW2", rgbw.as_object().unwrap());
    assert_eq!(states[0].0, "color:0");
    assert_eq!((states[0].1["color"].clone(), states[0].1["brightness"].clone(), states[0].1["mode"].clone()), (json!("#ff8000"), json!(70), json!("color")));
    assert_eq!(gen1::light_query("SHRGBW2", "color", &params(json!({"color": "#00ff00", "brightness": 40}))).unwrap(), "red=0&green=255&blue=0&turn=on&gain=40");
    // A Bulb changes mode itself.
    assert_eq!(gen1::light_query("SHBLB-1", "light", &params(json!({"color_temp": 4000}))).unwrap(), "mode=white&temp=4000");
    assert!(gen1::light_query("SHDM-2", "light", &State::new()).is_none());
}

#[test]
fn battery_and_protected_ones_are_found_but_not_driven() {
    let ht = identify(&json!({"type": "SHHT-1", "mac": "A4CF12F3AB05", "auth": false, "fw": "x"})).unwrap();
    assert!(!ht.supported && ht.note.as_deref().unwrap().contains("pile"));
    let locked = identify(&json!({"type": "SHPLG-S", "mac": "A4CF12F3AB06", "auth": true})).unwrap();
    assert!(!locked.supported && locked.note.as_deref() == Some("protégé par mot de passe"));
    let plug = identify(&json!({"type": "SHPLG-S", "mac": "A4CF12F3AB07", "auth": false})).unwrap();
    assert!(plug.supported && plug.model == "Shelly Plug S");
    // Its models are all named in the manifest.
    for name in gen1::driven_models() {
        assert!(MANIFEST.contains(&format!("\"{name}")), "{name} is missing from the manifest's models");
    }
    // A second generation one is still told by its RPC.
    assert!(!gen1::is_gen1(&json!({"id": "shellyplus1-a1", "app": "Plus1", "gen": 2, "mac": "A1"})));
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    device_at("192.168.1.60", "SHPLG-S", "A4CF12F3AB10", json!({}), json!({"relays": [{"ison": true}], "meters": [{"power": 12.0, "total": 60}]}));
    device_at("192.168.1.61", "SHSW-25", "A4CF12F3AB11", json!({"mode": "roller"}), json!({"rollers": [{"state": "stop", "current_pos": 80}]}));
    testing::answer_json("GET", "/relay/0", &json!({"ison": false}));
    let mine = shelly("192.168.1.60");
    let theirs = shelly("192.168.1.61");
    let d = mine.describe().unwrap();
    assert_eq!(d.devices.iter().map(|x| x.reference.as_str()).collect::<Vec<_>>(), vec!["relay:0"]);
    assert!(mine.read().unwrap().iter().all(|(r, _)| r == "relay:0"));
    // A roller of the other home is not driven through this one.
    let _ = mine.act("roller:0", "cover.position", "set", &params(json!({"position": 0})));
    mine.act("relay:0", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert!(testing::requests().iter().all(|r| !r.contains("192.168.1.61")), "{:?}", testing::requests());
    // Each source keeps its own generation and model.
    assert_eq!(theirs.describe().unwrap().devices[0].reference, "roller:0");
    // The scanner's id refuses another device at the same address.
    let pinned: Shelly = testing::open(json!({"host": "192.168.1.60", "device_id": "shelly-a4cf12f3ab11"}), None);
    assert!(matches!(pinned.describe(), Err(Error::Invalid(m)) if m.contains("another device")));
}
