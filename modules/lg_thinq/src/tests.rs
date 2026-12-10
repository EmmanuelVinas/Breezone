use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn answer(status: u16, body: Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: body.to_string().into_bytes() }
}

fn enum_rw(values: &[&str]) -> Value {
    json!({"mode": ["r", "w"], "type": "enum", "value": {"r": values, "w": values}})
}

/// An appliance of an account: (device of the list, profile, state).
type Appliance = (Value, Value, Value);

fn home() -> Vec<Appliance> {
    vec![
        (
            json!({"deviceId": "ac-1", "deviceInfo": {"deviceType": "DEVICE_AIR_CONDITIONER", "modelName": "PAC_910604_WW", "alias": "Clim salon", "reportable": true}}),
            json!({"property": {
                "airConJobMode": {"currentJobMode": enum_rw(&["AIR_CLEAN", "COOL", "AIR_DRY", "HEAT"])},
                "airFlow": {"windStrength": enum_rw(&["LOW", "MID", "HIGH", "AUTO"])},
                "operation": {"airConOperationMode": enum_rw(&["POWER_ON", "POWER_OFF"]), "airCleanOperationMode": {"mode": ["w"], "type": "enum", "value": {"w": ["START", "STOP"]}}},
                "temperature": {"currentTemperature": {"mode": ["r"], "type": "number"}, "targetTemperature": {"mode": ["r", "w"], "type": "range", "value": {"w": {"max": 30, "min": 18, "step": 1}}}}
            }}),
            json!({"airConJobMode": {"currentJobMode": "COOL"}, "airFlow": {"windStrength": "MID"}, "operation": {"airConOperationMode": "POWER_ON"},
                   "airQualitySensor": {"humidity": 40, "totalPollutionLevel": "GOOD"},
                   "temperature": {"currentTemperature": 77, "targetTemperature": 66, "unit": "F"},
                   "temperatureInUnits": [{"currentTemperature": 25, "targetTemperature": 19, "unit": "C"}, {"currentTemperature": 77, "targetTemperature": 66, "unit": "F"}]}),
        ),
        (
            json!({"deviceId": "dh-1", "deviceInfo": {"deviceType": "DEVICE_DEHUMIDIFIER", "modelName": "DH", "alias": "Cave"}}),
            json!({"property": {
                "airFlow": {"windStrengthLevel": enum_rw(&["LOW", "HIGH"])},
                "operation": {"dehumidifierOperationMode": enum_rw(&["POWER_ON", "POWER_OFF"])},
                "dehumidifierJobMode": {"currentJobMode": enum_rw(&["SMART_HUMIDITY", "INTENSIVE_DRY", "CLOTHES_DRY"])},
                "humidity": {"currentHumidity": {"mode": ["r"], "type": "range"}}
            }}),
            json!({"airFlow": {"windStrengthLevel": "HIGH"}, "dehumidifierJobMode": {"currentJobMode": "SMART_HUMIDITY"}, "humidity": {"currentHumidity": 80}, "operation": {"dehumidifierOperationMode": "POWER_ON"}}),
        ),
        (
            json!({"deviceId": "wm-1", "deviceInfo": {"deviceType": "DEVICE_WASHER", "modelName": "F4V", "alias": "Lave-linge"}}),
            json!({"property": [{"runState": {"currentState": {"mode": ["r"], "type": "enum"}}, "timer": {"remainHour": {"mode": ["r"]}, "remainMinute": {"mode": ["r"]}}}]}),
            json!([{"runState": {"currentState": "RINSING"}, "timer": {"remainHour": 1, "remainMinute": 5}, "location": {"locationName": "MAIN"}}]),
        ),
        (
            json!({"deviceId": "wt-1", "deviceInfo": {"deviceType": "DEVICE_WASHTOWER", "modelName": "WT", "alias": "Colonne"}}),
            json!({"property": [{"location": {"locationName": "UPPER"}, "runState": {}}, {"location": {"locationName": "LOWER"}, "runState": {}}]}),
            json!([{"location": {"locationName": "UPPER"}, "runState": {"currentState": "END"}, "timer": {"remainHour": 0, "remainMinute": 3}},
                   {"location": {"locationName": "LOWER"}, "runState": {"currentState": "DRYING"}, "timer": {"remainHour": 0, "remainMinute": 42}}]),
        ),
        (
            json!({"deviceId": "rf-1", "deviceInfo": {"deviceType": "DEVICE_REFRIGERATOR", "modelName": "GBB", "alias": "Frigo"}}),
            json!({"property": {"temperature": [{"locationName": "FRIDGE"}, {"locationName": "FREEZER"}], "doorStatus": [{"locationName": "MAIN"}]}}),
            json!({"temperature": [{"locationName": "FRIDGE", "targetTemperature": 4, "unit": "C"}, {"locationName": "FREEZER", "targetTemperature": -18, "unit": "C"}],
                   "doorStatus": [{"locationName": "MAIN", "doorState": "OPEN"}]}),
        ),
        (json!({"deviceId": "wp-1", "deviceInfo": {"deviceType": "DEVICE_WATER_PURIFIER", "modelName": "WP", "alias": "Fontaine"}}), json!({"property": {}}), json!({})),
    ]
}

/// Orders posted, as (appliance id, body).
type Posted = Rc<RefCell<Vec<(String, Value)>>>;

/// LG's server on the bench, for these accounts (token → appliances); an appliance in `offline`
/// is not connected.
fn lg(accounts: Vec<(&'static str, Vec<Appliance>)>, offline: &'static [&'static str]) -> Posted {
    testing::reset();
    let posted: Posted = Rc::default();
    let owner = |headers: &[(&str, &str)]| headers.iter().find(|(k, _)| *k == "Authorization").map(|(_, v)| v.trim_start_matches("Bearer ").to_string()).unwrap_or_default();
    let lists: Vec<(String, Vec<Value>)> = accounts.iter().map(|(t, a)| (t.to_string(), a.iter().map(|(d, _, _)| d.clone()).collect())).collect();
    testing::respond("GET", "lgthinq.com/devices", move |headers, _| {
        for (k, v) in [("x-api-key", "v6GFvkweNo7DK7yD3ylIZ9w52aKBU0eJ7wLXkSR3"), ("x-service-phase", "OP"), ("x-country", "FR")] {
            assert!(headers.iter().any(|(hk, hv)| *hk == k && *hv == v), "{k} missing: {headers:?}");
        }
        let id = headers.iter().find(|(k, _)| *k == "x-message-id").map(|(_, v)| v.to_string()).unwrap();
        assert_eq!(id.len(), 22, "{id}");
        match lists.iter().find(|(t, _)| *t == owner(headers)) {
            Some((_, list)) => answer(200, json!({"messageId": id, "timestamp": "", "response": list})),
            None => answer(401, json!({"error": {"code": "1103", "message": "Invalid token"}})),
        }
    });
    for (token, appliances) in accounts {
        for (d, profile, state) in appliances {
            let id = d["deviceId"].as_str().unwrap().to_string();
            let mine = move |headers: &[(&str, &str)]| owner(headers) == token;
            testing::respond("GET", &format!("/devices/{id}/profile"), move |h, _| {
                if mine(h) {
                    answer(200, json!({"response": profile}))
                } else {
                    answer(400, json!({"error": {"code": "1212", "message": "not owned"}}))
                }
            });
            let unplugged = offline.contains(&id.as_str());
            testing::respond("GET", &format!("/devices/{id}/state"), move |h, _| {
                if !mine(h) {
                    answer(400, json!({"error": {"code": "1212", "message": "not owned"}}))
                } else if unplugged {
                    answer(400, json!({"error": {"code": "1222", "message": "not connected"}}))
                } else {
                    answer(200, json!({"response": state}))
                }
            });
            let posted = posted.clone();
            let own = id.clone();
            testing::respond("POST", &format!("/devices/{id}/control"), move |h, body| {
                assert!(h.iter().any(|(k, v)| *k == "x-conditional-control" && *v == "true"));
                if !mine(h) {
                    return answer(400, json!({"error": {"code": "1212", "message": "not owned"}}));
                }
                posted.borrow_mut().push((own.clone(), serde_json::from_slice(body).unwrap()));
                answer(200, json!({"response": {}}))
            });
        }
    }
    posted
}

fn source(token: &str) -> LgThinq {
    testing::open(json!({"country": "fr"}), Some(json!({"token": token})))
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn the_appliances_of_a_home() {
    lg(vec![("pat-mine", home())], &[]);
    let t = source("pat-mine");
    let d = t.describe().unwrap();
    let names: Vec<(String, String)> = d.devices.iter().map(|x| (x.reference.clone(), x.name.clone())).collect();
    assert!(names.contains(&("ac-1".into(), "Clim salon".into())), "{names:?}");
    assert!(names.contains(&("dh-1/air".into(), "Cave air".into())), "{names:?}");
    assert!(names.contains(&("wm-1/cycle".into(), "Lave-linge".into())), "{names:?}");
    assert!(names.contains(&("wt-1/lower/remaining".into(), "Colonne bas fin".into())), "{names:?}");
    assert!(names.contains(&("rf-1/freezer".into(), "Frigo congélateur".into())), "{names:?}");
    assert!(names.contains(&("rf-1/door/main".into(), "Frigo porte".into())), "{names:?}");
    assert!(!names.iter().any(|(r, _)| r.starts_with("wp-1")), "an appliance Breezone does not know yet has no device");

    let states = testing::check(&t, MANIFEST);
    assert_eq!(states["ac-1"], params(json!({"on": true, "room_temp": 25.0, "setpoint": 19.0, "humidity": 40, "mode": "cooling", "demand": true, "air_quality": "good"})));
    assert_eq!(states["dh-1"], params(json!({"on": true, "speed": 100, "preset": "smart_humidity", "presets": ["smart_humidity", "intensive_dry", "clothes_dry"]})));
    assert_eq!(states["dh-1/air"], params(json!({"humidity": 80.0})));
    assert_eq!(states["wm-1/cycle"]["text"], json!("Rinçage"));
    assert_eq!(states["wm-1/remaining"], params(json!({"value": 65.0, "unit": "min"})));
    assert_eq!(states["wt-1/upper/cycle"]["text"], json!("Terminé"));
    assert_eq!(states["wt-1/upper/remaining"]["value"], json!(0.0), "a cycle over has no time left");
    assert_eq!(states["wt-1/lower/remaining"]["value"], json!(42.0));
    assert_eq!(states["rf-1/freezer"], params(json!({"value": -18.0, "unit": "°C"})));
    assert_eq!(states["rf-1/door/main"], params(json!({"open": true})));

    let diag = t.diagnostic().unwrap();
    let wp = diag["appliances"].as_array().unwrap().iter().find(|a| a["id"] == "wp-1").unwrap();
    assert_eq!(wp["supported"], json!(false));
    assert_eq!(wp["type"], json!("DEVICE_WATER_PURIFIER"));
    assert!(!diag.to_string().contains("pat-mine"), "the token stays out of the diagnostic");
}

#[test]
fn the_profile_is_read_once() {
    lg(vec![("pat-mine", home())], &[]);
    let t = source("pat-mine");
    t.read().unwrap();
    t.read().unwrap();
    // A new source of the same account (Breezone restarted) keeps them too.
    source("pat-mine").read().unwrap();
    let profiles = testing::requests().iter().filter(|r| r.contains("/profile")).count();
    assert_eq!(profiles, home().len(), "{:?}", testing::requests());
}

#[test]
fn an_appliance_not_connected_has_no_state() {
    lg(vec![("pat-mine", home())], &["wm-1"]);
    let states = source("pat-mine").read().unwrap();
    assert!(!states.iter().any(|(r, _)| r.starts_with("wm-1")));
    assert!(states.iter().any(|(r, _)| r == "ac-1"));
}

#[test]
fn orders_go_to_lg() {
    let posted = lg(vec![("pat-mine", home())], &[]);
    let t = source("pat-mine");
    t.describe().unwrap();
    let act = |r: &str, tr: &str, a: &str, p: Value| t.act(r, tr, a, &params(p)).unwrap();
    act("ac-1", "climate.zone", "set", json!({"mode": "heating", "setpoint": 21.5}));
    act("ac-1", "climate.zone", "set", json!({"mode": "stop"}));
    act("ac-1", "climate.zone", "set", json!({"setpoint": 22}));
    act("dh-1", "fan", "set", json!({"on": false}));
    act("dh-1", "fan", "set", json!({"speed": 30, "preset": "clothes_dry"}));
    let orders: Vec<(String, Value)> = posted.borrow().clone();
    assert_eq!(
        orders,
        vec![
            ("ac-1".into(), json!({"operation": {"airConOperationMode": "POWER_ON"}})),
            ("ac-1".into(), json!({"airConJobMode": {"currentJobMode": "HEAT"}})),
            ("ac-1".into(), json!({"temperature": {"targetTemperature": 21.5, "unit": "C"}})),
            ("ac-1".into(), json!({"operation": {"airConOperationMode": "POWER_OFF"}})),
            ("ac-1".into(), json!({"temperature": {"targetTemperature": 22, "unit": "C"}})),
            ("dh-1".into(), json!({"operation": {"dehumidifierOperationMode": "POWER_OFF"}})),
            ("dh-1".into(), json!({"airFlow": {"windStrengthLevel": "LOW"}})),
            ("dh-1".into(), json!({"dehumidifierJobMode": {"currentJobMode": "CLOTHES_DRY"}})),
        ]
    );
    assert!(testing::changed_count() >= 5);
    // A mode the appliance does not have, or an appliance that only tells: unsupported.
    assert!(matches!(t.act("ac-1", "climate.zone", "set", &params(json!({"mode": "auto"}))), Err(Error::Unsupported(_))));
    assert!(matches!(t.act("wm-1/cycle", "generic.sensor", "set", &State::new()), Err(Error::Unsupported(_))));
}

#[test]
fn lg_refusals_are_told_plainly() {
    lg(vec![("pat-mine", home())], &[]);
    let err = source("pat-wrong").describe().unwrap_err();
    assert!(matches!(&err, Error::Invalid(m) if m.contains("connect-pat.lgthinq.com")), "{err:?}");
    assert!(LgThinq::open(json!({"country": "France"}), Some(json!({"token": "x"}))).is_err());
    assert!(LgThinq::open(json!({}), None).is_err());
}

#[test]
fn the_server_of_the_country() {
    assert_eq!(api::base("FR"), "https://api-eic.lgthinq.com");
    assert_eq!(api::base("US"), "https://api-aic.lgthinq.com");
    assert_eq!(api::base("KR"), "https://api-kic.lgthinq.com");
    assert_eq!(api::base64url(&[0xfb, 0xff, 0x01]), "-_8B");
    assert_eq!(api::base64url(&[0u8; 16]).len(), 22);
}

#[test]
fn nothing_of_another_installation_shows() {
    let mut theirs = home();
    for (d, _, _) in &mut theirs {
        d["deviceId"] = json!(format!("{}-other", d["deviceId"].as_str().unwrap()));
        d["deviceInfo"]["alias"] = json!("Voisin");
    }
    let posted = lg(vec![("pat-mine", home()), ("pat-theirs", theirs)], &[]);
    let mine = source("pat-mine");
    let d = mine.describe().unwrap();
    assert!(d.devices.iter().all(|x| !x.reference.contains("-other") && x.name != "Voisin"), "{:?}", d.devices);
    assert!(mine.read().unwrap().iter().all(|(r, _)| !r.contains("-other")));
    assert!(mine.act("ac-1-other", "climate.zone", "set", &params(json!({"on": true}))).is_err());
    assert!(posted.borrow().is_empty());
    assert!(testing::requests().iter().all(|r| !r.contains("-other")), "{:?}", testing::requests());
    // Each account has its own client id, so LG keeps them apart too.
    let other = source("pat-theirs");
    assert_ne!(other.describe().unwrap().identity, d.identity);
    assert!(other.read().unwrap().iter().all(|(r, _)| r.contains("-other")));
}
