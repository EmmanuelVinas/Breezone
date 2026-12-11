use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;

const BASE: &str = "https://10.0.0.1/proxy/protect/integration/v1";

/// A console with a camera, a doorbell, a floodlight and two sensors, as the public API gives them
/// (uiprotect's fixtures), answering only to its key.
fn console(host: &str, key: &'static str, nvr: &str) {
    let base = format!("https://{host}/proxy/protect/integration/v1");
    let json = move |v: Value| {
        move |h: &[(&str, &str)], _: &[u8]| {
            if h.contains(&("X-API-KEY", key)) {
                Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
            } else {
                Answer { status: 401, headers: vec![], body: br#"{"error":"Unauthorized"}"#.to_vec() }
            }
        }
    };
    testing::respond("GET", &format!("{base}/meta/info"), json(json!({"applicationVersion": "6.0.53"})));
    testing::respond("GET", &format!("{base}/nvrs"), json(json!([{"id": nvr, "modelKey": "nvr", "name": "UDM Pro"}])));
    testing::respond(
        "GET",
        &format!("{base}/cameras"),
        json(json!([
            {"id": "cam1", "modelKey": "camera", "state": "CONNECTED", "name": "Allée", "mac": "AABBCCDDEEFF", "type": "UVC G4 Bullet", "featureFlags": {"smartDetectTypes": ["person", "vehicle"]}},
            {"id": "bell", "modelKey": "camera", "state": "DISCONNECTED", "name": "Entrée", "mac": "AABBCCDDEE00", "type": "UVC G4 Doorbell Pro"}
        ])),
    );
    testing::respond(
        "GET",
        &format!("{base}/lights"),
        json(json!([{"id": "fl1", "modelKey": "light", "state": "CONNECTED", "name": "Garage", "isPirMotionDetected": true, "isLightOn": false}])),
    );
    testing::respond(
        "GET",
        &format!("{base}/sensors"),
        json(json!([
            {"id": "s1", "modelKey": "sensor", "state": "CONNECTED", "name": "Porte du jardin", "mountType": "door", "isOpened": true, "isMotionDetected": false,
             "motionSettings": {"isEnabled": true}, "stats": {"temperature": {"value": 19.46, "status": "neutral"}, "humidity": {"value": 48.6}, "light": {"value": null}},
             "batteryStatus": {"percentage": 90, "isLow": false}, "leakSettings": {"isInternalEnabled": false}},
            {"id": "s2", "modelKey": "sensor", "state": "CONNECTED", "name": "Lave-linge", "mountType": "leak", "isOpened": null, "isMotionDetected": false,
             "motionSettings": {"isEnabled": false}, "stats": {}, "leakDetectedAt": 1735689000000_i64, "batteryStatus": {"percentage": 75}}
        ])),
    );
    let jpeg = |h: &[(&str, &str)], _: &[u8]| {
        if h.contains(&("X-API-KEY", "key-a")) || h.contains(&("X-API-KEY", "key-b")) {
            Answer { status: 200, headers: vec![], body: b"\xff\xd8\xff\xe0picture".to_vec() }
        } else {
            Answer { status: 401, headers: vec![], body: vec![] }
        }
    };
    testing::respond("GET", &format!("{base}/cameras/cam1/snapshot"), jpeg);
}

fn open(host: &str, key: &str) -> Protect {
    Protect::open(json!({"host": host}), Some(json!({"api_key": key}))).unwrap()
}

fn get(states: &[(String, State)], r: &str) -> Value {
    Value::Object(states.iter().find(|(x, _)| x == r).unwrap_or_else(|| panic!("{r}")).1.clone())
}

fn event(kind: &str, v: Value) -> Vec<u8> {
    json!({"type": kind, "item": v}).to_string().into_bytes()
}

#[test]
fn the_kinds_of_events() {
    assert_eq!(event_kind(&json!({"type": "smartDetectZone", "smartDetectTypes": ["person"]})).as_deref(), Some("person"));
    assert_eq!(event_kind(&json!({"type": "smartDetectLine", "smartDetectTypes": ["licensePlate"]})).as_deref(), Some("vehicle"));
    assert_eq!(event_kind(&json!({"type": "ring"})).as_deref(), Some("ring"));
    assert_eq!(event_kind(&json!({"type": "lightMotion"})), None);
}

#[test]
fn cameras_lights_and_sensors() {
    testing::reset();
    testing::set_now(1_735_690_000);
    console("10.0.0.1", "key-a", "nvr-a");
    let p = open("10.0.0.1", "key-a");
    let d = p.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref(), d.identity.as_deref()), ("UniFi Protect · UDM Pro", Some("6.0.53"), Some("unifi-protect-nvr-a")));
    let devices: Vec<(String, String, Vec<String>)> = d.devices.iter().map(|d| (d.reference.clone(), d.name.clone(), d.traits.clone())).collect();
    assert_eq!(
        devices,
        [
            ("cam-cam1".into(), "Allée".into(), vec!["camera@1".to_string()]),
            ("cam-bell".into(), "Entrée".into(), vec!["camera@1".into(), "button@1".into()]),
            ("light-fl1".into(), "Garage – détecteur".into(), vec!["sensor.motion@1".into()]),
            ("sensor-s1".into(), "Porte du jardin".into(), vec!["environment.sensor@1".into(), "sensor.contact@1".into(), "sensor.motion@1".into()]),
            ("sensor-s2".into(), "Lave-linge".into(), vec!["sensor.leak@1".into()]),
        ]
    );
    let r = p.read().unwrap();
    assert_eq!(get(&r, "cam-cam1"), json!({"online": true, "motion": false, "image_at": 1_735_689_960, "live": true}));
    assert_eq!(get(&r, "cam-bell")["online"], json!(false));
    assert_eq!(get(&r, "cam-bell")["buttons"], json!(1));
    assert_eq!(get(&r, "light-fl1"), json!({"motion": true}));
    assert_eq!(get(&r, "sensor-s1"), json!({"temperature": 19.5, "humidity": 49.0, "open": true, "motion": false, "battery": 90.0}));
    assert_eq!(get(&r, "sensor-s2"), json!({"leak": true, "battery": 75.0}));
    assert_eq!(testing::subscribed(), ["wss://10.0.0.1/proxy/protect/integration/v1/subscribe/events"]);
    let pic = p.picture("cam-cam1").unwrap();
    assert_eq!((pic.media_type.as_str(), &pic.data[..2]), ("image/jpeg", &b"\xff\xd8"[..]));
    assert!(p.act("cam-cam1", "camera", "set", &State::new()).is_err());
}

#[test]
fn motion_follows_the_events_and_a_ring_is_a_press() {
    testing::reset();
    testing::set_now(1_735_690_000);
    console("10.0.0.1", "key-a", "nvr-a");
    let p = open("10.0.0.1", "key-a");
    p.read().unwrap();
    let events = 1;
    p.on_message(
        events,
        &event("add", json!({"id": "e1", "modelKey": "event", "type": "smartDetectZone", "start": 1_735_690_000_000_i64, "device": "cam1", "smartDetectTypes": ["person"]})),
    )
    .unwrap();
    let r = p.read().unwrap();
    assert_eq!((get(&r, "cam-cam1")["motion"].clone(), get(&r, "cam-cam1")["last_event"].clone()), (json!(true), json!("person")));
    p.on_message(events, &event("update", json!({"id": "e1", "modelKey": "event", "smartDetectTypes": ["vehicle", "person"]}))).unwrap();
    assert_eq!(get(&p.read().unwrap(), "cam-cam1")["last_event"], json!("vehicle"));
    p.on_message(events, &event("update", json!({"id": "e1", "modelKey": "event", "end": 1_735_690_010_000_i64}))).unwrap();
    assert_eq!(get(&p.read().unwrap(), "cam-cam1")["motion"], json!(false));
    // A visitor rings at the doorbell.
    p.on_message(events, &event("add", json!({"id": "e2", "modelKey": "event", "type": "ring", "start": 1_735_690_020_000_i64, "device": "bell"}))).unwrap();
    assert_eq!(testing::presses(), [("cam-bell".to_string(), 1, "single".to_string())]);
    let bell = get(&p.read().unwrap(), "cam-bell");
    assert_eq!((bell["last_event"].clone(), bell["last_event_at"].clone(), bell["motion"].clone()), (json!("ring"), json!(1_735_690_020), json!(false)));
    // An event whose end was missed is over after two minutes.
    p.on_message(events, &event("add", json!({"id": "e3", "modelKey": "event", "type": "motion", "start": 1_735_690_030_000_i64, "device": "cam1"}))).unwrap();
    assert_eq!(get(&p.read().unwrap(), "cam-cam1")["motion"], json!(true));
    testing::set_now(1_735_690_200);
    assert_eq!(get(&p.read().unwrap(), "cam-cam1")["motion"], json!(false));
    assert!(testing::changed_count() >= 4);
}

#[test]
fn a_wrong_key_says_where_to_make_one() {
    testing::reset();
    console("10.0.0.1", "key-a", "nvr-a");
    let p = open("10.0.0.1", "nope");
    assert!(matches!(p.describe(), Err(Error::Invalid(e)) if e.contains("Control Plane")));
    assert!(matches!(p.picture("cam-cam1"), Err(Error::Invalid(_))));
    assert!(matches!(Protect::open(json!({"host": "10.0.0.1"}), None), Err(Error::Invalid(_))));
    testing::answer("GET", "https://10.0.0.9/proxy/protect/integration/v1/meta/info", 404, "Not Found");
    assert!(matches!(open("10.0.0.9", "k").describe(), Err(Error::Unsupported(_))));
}

#[test]
fn found_by_the_network_search() {
    testing::reset();
    testing::respond("GET", &format!("{BASE}/meta/info"), |_, _| Answer {
        status: 401,
        headers: vec![breezone_module_sdk::Header { name: "X-CSRF-Token".into(), value: "abc".into() }],
        body: br#"{"error":"Unauthorized"}"#.to_vec(),
    });
    assert_eq!(Protect::identify("10.0.0.1", None).unwrap().model, "UniFi Protect");
    testing::answer("GET", "https://10.0.0.2/proxy/protect/integration/v1/meta/info", 401, "Unauthorized");
    assert!(Protect::identify("10.0.0.2", None).is_none(), "any device asking a password is not a console");
}

/// Two homes, each with its console at the same address on its own network and its own key: a
/// source never reads the other's cameras, nor takes its events.
#[test]
fn the_live_video_is_the_rtsp_stream_of_the_console() {
    testing::reset();
    console("10.0.0.1", "key-a", "nvr-a");
    testing::answer_json("GET", &format!("{BASE}/cameras/cam1/rtsps-stream"), &json!({}));
    testing::answer_json("POST", &format!("{BASE}/cameras/cam1/rtsps-stream"), &json!({"high": "rtsps://10.0.0.1:7441/Ab12Cd34?enableSrtp"}));
    let config = json!({"host": "10.0.0.1"});
    let stream = Protect::live_stream(config.clone(), Some(json!({"api_key": "key-a"})), "cam-cam1").unwrap();
    assert_eq!(stream, json!({"url": "rtsp://10.0.0.1:7447/Ab12Cd34"}), "made, then read in plain RTSP");
    assert!(testing::requests().iter().any(|r| r == &format!("POST {BASE}/cameras/cam1/rtsps-stream")));
    assert!(Protect::live_stream(config.clone(), Some(json!({"api_key": "key-a"})), "cam-other").is_err(), "a camera of this console only");
    assert!(Protect::live_stream(config.clone(), Some(json!({"api_key": "key-a"})), "light-fl1").is_err());
    assert!(Protect::live_stream(config, Some(json!({"api_key": "key-b"})), "cam-cam1").is_err(), "another key opens nothing");
}

#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    console("10.0.0.1", "key-a", "nvr-a");
    let mine = Protect::open(json!({"host": "10.0.0.1", "device_id": "nvr-a"}), Some(json!({"api_key": "key-a"}))).unwrap();
    assert!(mine.describe().is_ok());
    // The other home's console answers at that address, to its own key only.
    console("10.0.0.1", "key-b", "nvr-b");
    assert!(matches!(mine.describe(), Err(Error::Invalid(_))), "our key opens nothing there");
    let theirs = Protect::open(json!({"host": "10.0.0.1", "device_id": "nvr-a"}), Some(json!({"api_key": "key-b"}))).unwrap();
    assert!(matches!(theirs.describe(), Err(Error::Unreachable(e)) if e.contains("address changed")));
    // An event of a subscription that is not this source's own is left aside.
    let other = open("10.0.0.1", "key-b");
    other.read().unwrap();
    other.on_message(99, &event("add", json!({"id": "x", "type": "motion", "start": 1, "device": "cam1"}))).unwrap();
    assert_eq!(get(&other.read().unwrap(), "cam-cam1")["motion"], json!(false));
    assert!(!other.diagnostic().unwrap().to_string().contains("key-b"));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
}
