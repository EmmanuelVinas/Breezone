use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn ok(v: Value) -> Value {
    let mut v = v;
    v["response_code"] = json!(0);
    v
}

/// A receiver with two zones.
fn receiver(host_: &str, device_id: &str, name: &str) {
    let base = format!("http://{host_}/YamahaExtendedControl/v1/");
    testing::answer_json(
        "GET",
        &format!("{base}system/getDeviceInfo"),
        &ok(json!({"model_name": "RX-V685", "destination": "BG", "device_id": device_id, "system_version": 2.73, "api_version": 2.08})),
    );
    testing::answer_json(
        "GET",
        &format!("{base}system/getFeatures"),
        &ok(json!({"zone": [
            {"id": "main", "input_list": ["hdmi1", "tv", "net_radio", "spotify", "bluetooth"], "range_step": [{"id": "volume", "min": 0, "max": 161, "step": 1}]},
            {"id": "zone2", "input_list": ["net_radio", "spotify"]}
        ]})),
    );
    testing::answer_json("GET", &format!("{base}system/getNameText"), &ok(json!({"input_list": [{"id": "hdmi1", "text": "Apple TV"}, {"id": "tv", "text": ""}]})));
    testing::answer_json("GET", &format!("{base}system/getNetworkStatus"), &ok(json!({"network_name": name})));
    testing::answer_json("GET", &format!("{base}main/getStatus"), &ok(json!({"power": "on", "volume": 80, "max_volume": 161, "mute": false, "input": "spotify"})));
    testing::answer_json("GET", &format!("{base}zone2/getStatus"), &ok(json!({"power": "standby", "volume": 20, "max_volume": 161, "mute": true, "input": "net_radio"})));
    testing::answer_json(
        "GET",
        &format!("{base}netusb/getPlayInfo"),
        &ok(json!({"input": "spotify", "playback": "play", "artist": "Daft Punk", "album": "Discovery", "track": "One More Time"})),
    );
    for path in ["main/setPower", "main/setVolume", "main/setMute", "main/setInput", "zone2/setPower", "netusb/setPlayback"] {
        testing::respond("GET", &format!("{base}{path}"), |_, _| Answer { status: 200, headers: vec![], body: br#"{"response_code":0}"#.to_vec() });
    }
}

/// The calls given, from the bench's record of requests.
fn given(host_: &str) -> Vec<String> {
    testing::requests().into_iter().filter(|r| r.contains(host_) && r.contains("/set")).map(|r| r.rsplit("/v1/").next().unwrap().to_string()).collect()
}

fn source(host_: &str) -> MusicCast {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn a_receiver_with_two_zones() {
    testing::reset();
    receiver("10.0.0.70", "00A0DEABCDEF", "Salon");
    let m = source("10.0.0.70");
    let d = m.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("Yamaha RX-V685", Some("musiccast-00a0deabcdef")));
    let names: Vec<(&str, &str)> = d.devices.iter().map(|x| (x.reference.as_str(), x.name.as_str())).collect();
    assert_eq!(names, [("main", "Salon"), ("zone2", "Salon zone 2")]);
    let states = testing::check(&m, MANIFEST);
    assert_eq!(
        states["main"],
        params(
            json!({"on": true, "model": "Yamaha RX-V685", "volume": 50, "muted": false, "input": "Spotify", "inputs": ["Apple TV", "TV", "Net Radio", "Spotify", "Bluetooth"], "playing": true, "title": "One More Time — Daft Punk"})
        )
    );
    assert_eq!(states["zone2"]["on"], json!(false));
    assert!(!states["zone2"].contains_key("title"), "a zone in standby plays nothing");
}

#[test]
fn power_volume_input_and_keys() {
    testing::reset();
    receiver("10.0.0.71", "A1", "Salon");
    let m = source("10.0.0.71");
    m.act("main", "media.tv", "set", &params(json!({"volume": 25, "muted": true}))).unwrap();
    m.act("main", "media.tv", "select_input", &params(json!({"input": "Apple TV"}))).unwrap();
    m.act("zone2", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    m.act("main", "media.tv", "key", &params(json!({"key": "play_pause"}))).unwrap();
    m.act("main", "media.tv", "key", &params(json!({"key": "right"}))).unwrap();
    assert_eq!(
        given("10.0.0.71"),
        [
            "main/setVolume?volume=40",
            "main/setMute?enable=true",
            "main/setInput?input=hdmi1",
            "zone2/setPower?power=standby",
            "netusb/setPlayback?playback=pause",
            "netusb/setPlayback?playback=next"
        ]
    );
    assert!(matches!(m.act("main", "media.tv", "select_input", &params(json!({"input": "Phono"}))), Err(Error::Invalid(_))));
    assert!(matches!(m.act("zone3", "media.tv", "set", &params(json!({"on": true}))), Err(Error::Unsupported(_))));
    assert!(matches!(m.act("main", "media.tv", "key", &params(json!({"key": "home"}))), Err(Error::Unsupported(_))));
}

#[test]
fn found_on_the_network_and_another_unit_at_the_address() {
    testing::reset();
    receiver("10.0.0.72", "B2", "Cuisine");
    let found = MusicCast::identify("10.0.0.72", None).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref()), ("Yamaha RX-V685", Some("b2")));
    assert!(MusicCast::identify("10.0.0.99", None).is_none());
    let other: MusicCast = testing::open(json!({"host": "10.0.0.72", "device_id": "c3"}), None);
    assert!(other.describe().is_err());
}

#[test]
fn two_installations_see_only_their_own_receiver() {
    testing::reset();
    receiver("10.0.0.73", "AA", "Maison A");
    receiver("10.0.0.74", "BB", "Maison B");
    let a = source("10.0.0.73");
    assert_eq!(a.describe().unwrap().devices[0].name, "Maison A");
    assert_eq!(source("10.0.0.74").describe().unwrap().devices[0].name, "Maison B");
    a.act("main", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(given("10.0.0.73").len(), 1);
    assert!(given("10.0.0.74").is_empty());
}
