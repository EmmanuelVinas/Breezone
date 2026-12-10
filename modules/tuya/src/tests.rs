use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn spec(entries: &[(&str, &str, Value)]) -> Value {
    let list: Vec<Value> = entries.iter().map(|(code, kind, values)| json!({"code": code, "type": kind, "values": values.to_string()})).collect();
    json!({"category": "x", "functions": list, "status": list})
}

fn ok(result: Value) -> Vec<u8> {
    json!({"success": true, "result": result, "t": 1}).to_string().into_bytes()
}

fn answer(status: u16, body: Vec<u8>) -> host::Answer {
    host::Answer { status, headers: vec![], body }
}

/// The devices of an account, with their specifications.
struct Account {
    uid: &'static str,
    devices: Vec<(Value, Value)>,
}

fn home() -> Account {
    let int = |min: i64, max: i64, scale: i64, unit: &str| json!({"min": min, "max": max, "scale": scale, "step": 1, "unit": unit});
    let bool_ = json!({});
    Account {
        uid: "eu1700000000abc",
        devices: vec![
            (
                json!({"id": "plug1", "name": "Bouilloire", "category": "cz", "product_name": "Smart Plug", "online": true, "local_key": "secretkey123",
                       "status": [{"code": "switch_1", "value": true}, {"code": "cur_power", "value": 18150}, {"code": "cur_voltage", "value": 2312}, {"code": "cur_current", "value": 7890}, {"code": "countdown_1", "value": 0}]}),
                spec(&[
                    ("switch_1", "Boolean", bool_.clone()),
                    ("cur_power", "Integer", int(0, 50000, 1, "W")),
                    ("cur_voltage", "Integer", int(0, 5000, 1, "V")),
                    ("cur_current", "Integer", int(0, 30000, 0, "mA")),
                ]),
            ),
            (
                json!({"id": "strip1", "name": "Bureau", "category": "pc", "online": true,
                       "status": [{"code": "switch_1", "value": true}, {"code": "switch_2", "value": false}, {"code": "switch_usb1", "value": true}, {"code": "cur_power", "value": 520}]}),
                spec(&[
                    ("switch_1", "Boolean", bool_.clone()),
                    ("switch_2", "Boolean", bool_.clone()),
                    ("switch_usb1", "Boolean", bool_.clone()),
                    ("cur_power", "Integer", int(0, 50000, 1, "W")),
                ]),
            ),
            (
                json!({"id": "bulb1", "name": "Salon", "category": "dj", "online": true,
                       "status": [{"code": "switch_led", "value": true}, {"code": "work_mode", "value": "white"}, {"code": "bright_value_v2", "value": 500}, {"code": "temp_value_v2", "value": 1000},
                                  {"code": "colour_data_v2", "value": "{\"h\":120,\"s\":1000,\"v\":800}"}]}),
                spec(&[
                    ("switch_led", "Boolean", bool_.clone()),
                    ("work_mode", "Enum", json!({"range": ["white", "colour", "scene", "music"]})),
                    ("bright_value_v2", "Integer", int(10, 1000, 0, "")),
                    ("temp_value_v2", "Integer", int(0, 1000, 0, "")),
                    ("colour_data_v2", "Json", json!({})),
                ]),
            ),
            (
                json!({"id": "curtain1", "name": "Rideau", "category": "cl", "online": true,
                       "status": [{"code": "control", "value": "stop"}, {"code": "percent_control", "value": 40}, {"code": "percent_state", "value": 35}]}),
                spec(&[
                    ("control", "Enum", json!({"range": ["open", "stop", "close"]})),
                    ("percent_control", "Integer", int(0, 100, 0, "%")),
                    ("percent_state", "Integer", int(0, 100, 0, "%")),
                ]),
            ),
            (
                json!({"id": "trv1", "name": "Chambre", "category": "wkf", "online": true,
                       "status": [{"code": "switch", "value": true}, {"code": "temp_set", "value": 195}, {"code": "temp_current", "value": 182}, {"code": "battery_percentage", "value": 76}]}),
                spec(&[
                    ("switch", "Boolean", bool_.clone()),
                    ("temp_set", "Integer", int(50, 350, 1, "℃")),
                    ("temp_current", "Integer", int(-200, 500, 1, "℃")),
                    ("battery_percentage", "Integer", int(0, 100, 0, "%")),
                ]),
            ),
            (
                json!({"id": "ac1", "name": "Clim", "category": "kt", "online": true,
                       "status": [{"code": "switch", "value": true}, {"code": "temp_set", "value": 24}, {"code": "temp_current", "value": 27}, {"code": "mode", "value": "cold"}]}),
                spec(&[
                    ("switch", "Boolean", bool_.clone()),
                    ("temp_set", "Integer", int(16, 30, 0, "℃")),
                    ("temp_current", "Integer", int(-20, 50, 0, "℃")),
                    ("mode", "Enum", json!({"range": ["cold", "hot", "wet", "wind", "auto"]})),
                ]),
            ),
            (
                json!({"id": "fan1", "name": "Ventilo", "category": "fs", "online": true,
                       "status": [{"code": "switch", "value": true}, {"code": "fan_speed", "value": "2"}, {"code": "mode", "value": "nature"}, {"code": "switch_horizontal", "value": false}, {"code": "fan_direction", "value": "forward"}]}),
                spec(&[
                    ("switch", "Boolean", bool_.clone()),
                    ("fan_speed", "Enum", json!({"range": ["1", "2", "3", "4"]})),
                    ("mode", "Enum", json!({"range": ["nature", "sleep", "normal"]})),
                    ("switch_horizontal", "Boolean", bool_.clone()),
                    ("fan_direction", "Enum", json!({"range": ["forward", "reverse"]})),
                ]),
            ),
            (
                json!({"id": "th1", "name": "Cave", "category": "wsdcg", "online": true,
                       "status": [{"code": "va_temperature", "value": 143}, {"code": "va_humidity", "value": 71}, {"code": "battery_percentage", "value": 90}]}),
                spec(&[
                    ("va_temperature", "Integer", int(-200, 600, 1, "℃")),
                    ("va_humidity", "Integer", int(0, 100, 0, "%")),
                    ("battery_percentage", "Integer", int(0, 100, 0, "%")),
                ]),
            ),
            (
                json!({"id": "door1", "name": "Entrée", "category": "mcs", "online": true,
                       "status": [{"code": "doorcontact_state", "value": true}, {"code": "battery_percentage", "value": 100}]}),
                spec(&[("doorcontact_state", "Boolean", bool_.clone()), ("battery_percentage", "Integer", int(0, 100, 0, "%"))]),
            ),
            (
                json!({"id": "air1", "name": "Air", "category": "hjjcy", "online": true,
                       "status": [{"code": "co2_value", "value": 640}, {"code": "pm25_value", "value": 12}, {"code": "temp_indoor", "value": 215}]}),
                spec(&[("co2_value", "Integer", int(0, 5000, 0, "ppm")), ("pm25_value", "Integer", int(0, 999, 0, "ug/m3")), ("temp_indoor", "Integer", int(-200, 600, 1, "℃"))]),
            ),
            (
                json!({"id": "away1", "name": "Garage", "category": "kg", "online": false, "status": [{"code": "switch_1", "value": false}]}),
                spec(&[("switch_1", "Boolean", bool_.clone())]),
            ),
        ],
    }
}

/// Commands posted, as (device id, body).
type Posted = Rc<RefCell<Vec<(String, Value)>>>;

/// Tuya's cloud on the bench, for these accounts: it checks the signature of each request.
fn cloud(accounts: Vec<(&'static str, &'static str, Account)>) -> Posted {
    testing::reset();
    let posted: Posted = Rc::default();
    let signers: Vec<Rc<Cloud>> = accounts.iter().map(|(id, secret, _)| Rc::new(Cloud { base: String::new(), id: id.to_string(), secret: secret.to_string() })).collect();
    let all = signers.clone();
    testing::respond("GET", "/v1.0/token?grant_type=1", move |headers, _| {
        let get = |n: &str| headers.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string()).unwrap_or_default();
        let Some(s) = all.iter().find(|s| s.id == get("client_id")) else {
            return answer(200, b"{\"success\":false,\"code\":2009,\"msg\":\"clientId is invalid\"}".to_vec());
        };
        assert_eq!(get("sign"), s.sign("GET", "/v1.0/token?grant_type=1", b"", "", &get("t")));
        answer(200, ok(json!({"access_token": format!("token-{}", s.id), "expire_time": 7200, "uid": "x"})))
    });
    for ((_, _, account), signer) in accounts.into_iter().zip(signers) {
        let uid = account.uid;
        let devices: Vec<Value> = account.devices.iter().map(|(d, _)| d.clone()).collect();
        let s = signer.clone();
        testing::respond("GET", &format!("/v1.0/users/{uid}/devices"), move |headers, _| {
            let get = |n: &str| headers.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string()).unwrap_or_default();
            assert_eq!(get("access_token"), format!("token-{}", s.id));
            assert_eq!(get("sign"), s.sign("GET", &format!("/v1.0/users/{uid}/devices"), b"", &get("access_token"), &get("t")));
            answer(200, ok(json!(devices)))
        });
        for (d, sp) in account.devices {
            let id = d["id"].as_str().unwrap().to_string();
            let sp = sp.clone();
            let numbered = sp.clone();
            testing::respond("GET", &format!("/v1.0/devices/{id}/specifications"), move |_, _| answer(200, ok(sp.clone())));
            testing::respond("GET", &format!("/v1.1/devices/{id}/specifications"), move |_, _| answer(200, ok(numbered.clone())));
            let posted = posted.clone();
            let s = signer.clone();
            let path = format!("/v1.0/devices/{id}/commands");
            testing::respond("POST", &path.clone(), move |headers, body| {
                let get = |n: &str| headers.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string()).unwrap_or_default();
                assert_eq!(get("sign"), s.sign("POST", &path, body, &get("access_token"), &get("t")));
                posted.borrow_mut().push((id.clone(), serde_json::from_slice(body).unwrap()));
                answer(200, ok(json!(true)))
            });
        }
    }
    posted
}

fn source(id: &str, uid: &str) -> Tuya {
    Tuya::open(json!({"access_id": id, "uid": uid, "region": "eu"}), Some(json!({"access_secret": "s3cret"}))).unwrap()
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn the_devices_of_a_home() {
    cloud(vec![("abc", "s3cret", home())]);
    let t = source("abc", "eu1700000000abc");
    let d = t.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("tuya-eu1700000000abc"));
    let names: Vec<(String, String)> = d.devices.iter().map(|x| (x.reference.clone(), x.name.clone())).collect();
    assert!(names.contains(&("plug1".into(), "Bouilloire".into())), "{names:?}");
    assert!(names.contains(&("strip1/switch_2".into(), "Bureau 2".into())), "{names:?}");
    assert!(names.contains(&("strip1/switch_usb1".into(), "Bureau USB 1".into())), "{names:?}");
    assert!(names.contains(&("strip1/power".into(), "Bureau".into())), "{names:?}");
    assert!(names.contains(&("air1/pm25_value".into(), "Air PM2.5".into())), "{names:?}");
    let plug = d.devices.iter().find(|x| x.reference == "plug1").unwrap();
    assert_eq!(plug.traits, ["switch.relay@1", "energy.power@1"]);

    let states = testing::check(&t, MANIFEST);
    assert_eq!(states["plug1"]["on"], json!(true));
    assert_eq!(states["plug1"]["power"], json!(1815.0));
    assert_eq!(states["plug1"]["voltage"], json!(231.2));
    assert_eq!(states["plug1"]["current"], json!(7.89));
    assert_eq!(states["strip1/switch_2"]["on"], json!(false));
    assert_eq!(states["strip1/power"]["power"], json!(52.0));
    assert_eq!(states["bulb1"], params(json!({"on": true, "brightness": 50, "color_temp": 6500, "mode": "white", "color_temp_min": 2700, "color_temp_max": 6500})));
    assert_eq!(states["curtain1"]["position"], json!(35));
    assert_eq!(states["curtain1"]["target"], json!(40));
    assert_eq!(states["trv1"], params(json!({"on": true, "room_temp": 18.2, "setpoint": 19.5, "mode": "heating", "demand": true, "battery": 76.0})));
    assert_eq!(states["ac1"]["mode"], json!("cooling"));
    assert_eq!(states["ac1"]["setpoint"], json!(24.0));
    assert_eq!(
        states["fan1"],
        params(json!({"on": true, "speed": 50, "presets": ["nature", "sleep", "normal"], "preset": "nature", "oscillating": false, "direction": "forward"}))
    );
    assert_eq!(states["th1"], params(json!({"temperature": 14.3, "humidity": 71.0, "battery": 90.0})));
    assert_eq!(states["door1"], params(json!({"open": true, "battery": 100.0})));
    assert_eq!(states["air1/sensors"], params(json!({"co2": 640.0, "temperature": 21.5})));
    assert_eq!(states["air1/pm25_value"], params(json!({"value": 12.0, "unit": "µg/m³"})));
    // Offline: no state, so Breezone shows it unavailable.
    assert!(!states.contains_key("away1"));
    // The countdown has no place, and says so.
    let diag = t.diagnostic().unwrap();
    let plug = diag["devices"].as_array().unwrap().iter().find(|d| d["id"] == "plug1").unwrap();
    assert_eq!(plug["codes_left_aside"], json!(["countdown_1"]));
    assert!(!diag.to_string().contains("secretkey123"), "the local key stays out of the diagnostic");
}

#[test]
fn orders_go_through_the_cloud() {
    let posted = cloud(vec![("abc", "s3cret", home())]);
    let t = source("abc", "eu1700000000abc");
    t.describe().unwrap();
    let act = |r: &str, tr: &str, a: &str, p: Value| t.act(r, tr, a, &params(p)).unwrap();
    act("strip1/switch_usb1", "switch.relay", "set", json!({"on": false}));
    act("bulb1", "light", "set", json!({"brightness": 30}));
    act("bulb1", "light", "set", json!({"color": "#ff0000", "brightness": 100}));
    act("bulb1", "light", "set", json!({"color_temp": 2700}));
    act("curtain1", "cover.position", "set", json!({"position": 80}));
    act("curtain1", "cover.position", "stop", json!({}));
    act("trv1", "climate.zone", "set", json!({"setpoint": 21.5}));
    act("ac1", "climate.zone", "set", json!({"mode": "heating", "setpoint": 22}));
    act("ac1", "climate.zone", "set", json!({"mode": "stop"}));
    act("fan1", "fan", "set", json!({"speed": 100, "preset": "sleep", "oscillating": true, "direction": "reverse"}));
    let commands: Vec<(String, Value)> = posted.borrow().iter().map(|(id, b)| (id.clone(), b["commands"].clone())).collect();
    assert_eq!(
        commands,
        vec![
            ("strip1".into(), json!([{"code": "switch_usb1", "value": false}])),
            ("bulb1".into(), json!([{"code": "bright_value_v2", "value": 300}])),
            ("bulb1".into(), json!([{"code": "work_mode", "value": "colour"}, {"code": "colour_data_v2", "value": {"h": 0, "s": 1000, "v": 1000}}])),
            ("bulb1".into(), json!([{"code": "work_mode", "value": "white"}, {"code": "temp_value_v2", "value": 0}])),
            ("curtain1".into(), json!([{"code": "percent_control", "value": 80}])),
            ("curtain1".into(), json!([{"code": "control", "value": "stop"}])),
            ("trv1".into(), json!([{"code": "temp_set", "value": 215}])),
            ("ac1".into(), json!([{"code": "switch", "value": true}, {"code": "mode", "value": "hot"}, {"code": "temp_set", "value": 22}])),
            ("ac1".into(), json!([{"code": "switch", "value": false}])),
            (
                "fan1".into(),
                json!([{"code": "fan_speed", "value": "4"}, {"code": "mode", "value": "sleep"}, {"code": "switch_horizontal", "value": true}, {"code": "fan_direction", "value": "reverse"}])
            ),
        ]
    );
    assert!(testing::changed_count() >= 10);
    let err = t.act("bulb1", "light", "blink", &State::new()).unwrap_err();
    assert!(matches!(err, Error::Unsupported(_)), "{err:?}");
}

#[test]
fn a_light_in_colour() {
    let mut account = home();
    let bulb = account.devices.iter_mut().find(|(d, _)| d["id"] == "bulb1").unwrap();
    bulb.0["status"][1]["value"] = json!("colour");
    let posted = cloud(vec![("abc", "s3cret", account)]);
    let t = source("abc", "eu1700000000abc");
    let states = testing::check(&t, MANIFEST);
    assert_eq!(states["bulb1"]["mode"], json!("color"));
    assert_eq!(states["bulb1"]["color"], json!(map::hex_of(120.0, 1.0, 1.0)));
    assert_eq!(states["bulb1"]["brightness"], json!(80));
    // In colour, the brightness is the value of the colour.
    t.act("bulb1", "light", "set", &params(json!({"brightness": 50}))).unwrap();
    assert_eq!(posted.borrow()[0].1["commands"], json!([{"code": "colour_data_v2", "value": {"h": 120, "s": 1000, "v": 500}}]));
}

#[test]
fn nothing_of_another_installation_shows() {
    let mut other = home();
    other.uid = "eu1700000000xyz";
    for (d, _) in &mut other.devices {
        let id = format!("{}-other", d["id"].as_str().unwrap());
        d["id"] = json!(id);
        d["name"] = json!("Voisin");
    }
    let posted = cloud(vec![("abc", "s3cret", home()), ("xyz", "s3cret", other)]);
    let mine = source("abc", "eu1700000000abc");
    let d = mine.describe().unwrap();
    assert!(d.devices.iter().all(|x| !x.reference.contains("-other") && x.name != "Voisin"), "{:?}", d.devices);
    let states = mine.read().unwrap();
    assert!(states.iter().all(|(r, _)| !r.contains("-other")));
    // A device of the other home cannot be driven from this one.
    assert!(mine.act("plug1-other", "switch.relay", "set", &params(json!({"on": true}))).is_err());
    assert!(posted.borrow().is_empty());
    assert!(testing::requests().iter().all(|r| !r.contains("xyz") && !r.contains("-other")), "{:?}", testing::requests());
    // Each home keeps its own token.
    let theirs = source("xyz", "eu1700000000xyz");
    assert!(theirs.describe().unwrap().devices.iter().all(|x| x.reference.contains("-other")));
}

#[test]
fn the_token_is_kept_then_renewed() {
    cloud(vec![("abc", "s3cret", home())]);
    let t = source("abc", "eu1700000000abc");
    t.read().unwrap();
    t.read().unwrap();
    let tokens = testing::requests().iter().filter(|r| r.contains("/token")).count();
    assert_eq!(tokens, 1, "{:?}", testing::requests());
    // Tuya says the token is no longer valid: a new one, then the request again.
    host::store_set("token:abc", Some(json!({"token": "stale", "until": host::now() + 3600}).to_string().as_bytes()));
    testing::respond("GET", "/v1.0/users/eu1700000000abc/devices", |headers, _| {
        if headers.iter().any(|(k, v)| *k == "access_token" && *v == "stale") {
            answer(200, b"{\"success\":false,\"code\":1010,\"msg\":\"token invalid\"}".to_vec())
        } else {
            answer(200, ok(json!([])))
        }
    });
    assert!(t.read().unwrap().is_empty());
}

#[test]
fn refusals_say_what_to_check() {
    cloud(vec![("abc", "s3cret", home())]);
    let wrong = source("nope", "eu1700000000abc");
    let err = format!("{:?}", wrong.describe().unwrap_err());
    assert!(err.contains("Access ID"), "{err}");
    testing::respond("GET", "/v1.0/users/bad/devices", |_, _| answer(200, b"{\"success\":false,\"code\":1106,\"msg\":\"permission deny\"}".to_vec()));
    let err = format!("{:?}", source("abc", "bad").describe().unwrap_err());
    assert!(err.contains("UID"), "{err}");
}

#[test]
fn the_form_is_checked() {
    let open = |c: Value, s: Value| Tuya::open(c, Some(s)).err();
    assert!(open(json!({"uid": "a"}), json!({"access_secret": "s"})).is_some());
    assert!(open(json!({"access_id": "i", "uid": "a"}), json!({})).is_some());
    assert!(open(json!({"access_id": "i", "uid": "a/../b"}), json!({"access_secret": "s"})).is_some());
    assert!(open(json!({"access_id": "i", "uid": "a", "region": "mars"}), json!({"access_secret": "s"})).is_some());
    assert_eq!(cloud::base("us").unwrap(), "https://openapi.tuyaus.com");
    assert_eq!(cloud::base("").unwrap(), "https://openapi.tuyaeu.com");
}

#[test]
fn a_new_device_comes_at_the_next_reading() {
    let mut account = home();
    let later = account.devices.pop().unwrap();
    cloud(vec![("abc", "s3cret", account)]);
    let t = source("abc", "eu1700000000abc");
    assert!(!t.describe().unwrap().devices.iter().any(|d| d.reference == "away1"));
    let mut account = home();
    account.devices.last_mut().unwrap().0["online"] = json!(true);
    let _ = later;
    cloud(vec![("abc", "s3cret", account)]);
    let read = t.read().unwrap();
    assert!(read.iter().any(|(r, _)| r == "away1"), "read before described: Breezone describes the source again");
}

// The local network.

use local::Version;

const KEY: &str = "0123456789abcdef";
const PLUG_IP: [u8; 4] = [192, 168, 1, 50];
const BULB_IP: [u8; 4] = [192, 168, 1, 51];

/// A specification whose codes carry the numbers of their data points (version 1.1).
fn numbered(entries: &[(&str, &str, Value, u32)]) -> Value {
    let list: Vec<Value> = entries.iter().map(|(code, kind, values, dp)| json!({"code": code, "type": kind, "values": values.to_string(), "dp_id": dp})).collect();
    json!({"category": "x", "functions": list, "status": list})
}

/// A plug and a bulb with their local keys, and a plug never heard on the local network.
fn lan_home() -> Account {
    let int = |min: i64, max: i64, scale: i64| json!({"min": min, "max": max, "scale": scale, "step": 1});
    Account {
        uid: "eu1700000000lan",
        devices: vec![
            (
                json!({"id": "lp1", "name": "Bouilloire", "category": "cz", "online": true, "local_key": KEY,
                       "status": [{"code": "switch_1", "value": true}, {"code": "cur_power", "value": 0}]}),
                numbered(&[("switch_1", "Boolean", json!({}), 1), ("cur_power", "Integer", int(0, 50000, 1), 19)]),
            ),
            (
                json!({"id": "lb1", "name": "Salon", "category": "dj", "online": true, "local_key": KEY,
                       "status": [{"code": "switch_led", "value": false}, {"code": "work_mode", "value": "white"}, {"code": "bright_value_v2", "value": 10}]}),
                numbered(&[
                    ("switch_led", "Boolean", json!({}), 20),
                    ("work_mode", "Enum", json!({"range": ["white", "colour"]}), 21),
                    ("bright_value_v2", "Integer", int(10, 1000, 0), 22),
                    ("temp_value_v2", "Integer", int(0, 1000, 0), 23),
                    ("colour_data_v2", "Json", json!({}), 24),
                ]),
            ),
            (
                json!({"id": "far1", "name": "Garage", "category": "cz", "online": true, "local_key": KEY,
                       "status": [{"code": "switch_1", "value": false}]}),
                numbered(&[("switch_1", "Boolean", json!({}), 1)]),
            ),
        ],
    }
}

/// A Tuya device on the bench, on TCP 6668: the device's side of the protocol.
struct Fake {
    version: Version,
    key: [u8; 16],
    dps: serde_json::Map<String, Value>,
    session: Option<[u8; 16]>,
    nonces: Option<([u8; 16], [u8; 16])>,
    /// The orders it was given, as data points.
    orders: Vec<Value>,
    /// Answers `data unvalid` to a question that does not list its data points.
    device22: bool,
}

impl Fake {
    fn new(version: Version, dps: Value) -> Self {
        Fake { version, key: KEY.as_bytes().try_into().unwrap(), dps: dps.as_object().unwrap().clone(), session: None, nonces: None, orders: vec![], device22: false }
    }

    /// What the module sent, deciphered (no return code in its frames).
    fn read(&self, data: &[u8]) -> Option<(u32, Vec<u8>)> {
        let key = self.session.unwrap_or(self.key);
        if self.version == Version::V35 {
            let len = u32::from_be_bytes(data[14..18].try_into().unwrap()) as usize;
            let mut plain = crypto::gcm_decrypt(&key, &data[18..30].try_into().unwrap(), &data[4..18], &data[30..18 + len - 16], &data[18 + len - 16..18 + len])?;
            if plain.starts_with(b"3.5\0") {
                plain.drain(..15);
            }
            return Some((u32::from_be_bytes(data[10..14].try_into().unwrap()), plain));
        }
        // Another key: nothing the device can read, it says nothing.
        let f = local::open(self.version, &key, data)?;
        Some((f.cmd, f.payload))
    }

    fn frame(&self, cmd: u32, payload: &[u8]) -> Vec<u8> {
        local::pack(self.version, &self.session.unwrap_or(self.key), 1, cmd, payload, Some(0), [9; 12])
    }

    fn answer(&mut self, data: &[u8]) -> Vec<Vec<u8>> {
        let Some((cmd, payload)) = self.read(data) else { return vec![] };
        match cmd {
            local::NEG_START => {
                let theirs: [u8; 16] = payload[..16].try_into().unwrap();
                let mine = [7u8; 16];
                self.nonces = Some((theirs, mine));
                let mut answer = mine.to_vec();
                answer.extend(crypto::hmac(&self.key, &theirs));
                vec![self.frame(local::NEG_RESPONSE, &answer)]
            }
            local::NEG_FINISH => {
                let (theirs, mine) = self.nonces.unwrap();
                assert_eq!(payload, crypto::hmac(&self.key, &mine), "the module proves it has the key");
                let mut mixed = [0u8; 16];
                for i in 0..16 {
                    mixed[i] = theirs[i] ^ mine[i];
                }
                self.session = Some(match self.version {
                    Version::V35 => crypto::gcm_encrypt(&self.key, &theirs[..12].try_into().unwrap(), &[], &mixed).0.try_into().unwrap(),
                    _ => crypto::encrypt_block(&self.key, mixed),
                });
                vec![]
            }
            local::DP_QUERY if self.device22 => vec![self.frame(cmd, b"json obj data unvalid")],
            local::DP_QUERY | local::DP_QUERY_NEW => vec![self.frame(cmd, json!({"devId": "x", "dps": self.dps}).to_string().as_bytes())],
            local::CONTROL_NEW if self.version == Version::V33 => {
                // device22's question: its data points listed.
                let asked: Value = serde_json::from_slice(&payload).unwrap();
                assert!(asked["dps"].as_object().is_some_and(|d| d.contains_key("1")));
                vec![self.frame(cmd, json!({"dps": self.dps}).to_string().as_bytes())]
            }
            local::CONTROL | local::CONTROL_NEW => {
                let order: Value = serde_json::from_slice(&payload).unwrap();
                let dps = if self.version == Version::V33 { order["dps"].clone() } else { order["data"]["dps"].clone() };
                self.dps.extend(dps.as_object().unwrap().clone());
                self.orders.push(dps.clone());
                // As a real one, it says what changed.
                vec![self.frame(8, json!({"dps": dps, "t": 1}).to_string().as_bytes())]
            }
            local::HEART_BEAT => vec![self.frame(cmd, b"")],
            other => panic!("command {other} not expected"),
        }
    }
}

type Lan = Rc<RefCell<BTreeMap<String, Fake>>>;

/// The devices of the local network, by address.
fn lan(devices: Vec<([u8; 4], Fake)>) -> Lan {
    let lan: Lan = Rc::new(RefCell::new(devices.into_iter().map(|(ip, f)| (std::net::Ipv4Addr::from(ip).to_string(), f)).collect()));
    let on = lan.clone();
    testing::answer_sent(move |sub, data| {
        let url = testing::subscribed()[sub as usize - 1].clone();
        let Some(ip) = url.strip_prefix("tcp://").and_then(|u| u.strip_suffix(":6668")) else { return vec![] };
        on.borrow_mut().get_mut(ip).map(|d| d.answer(data)).unwrap_or_default()
    });
    lan
}

/// What a device broadcasts on 6667 (on 6667 too for 3.5, in the frame of 3.5).
fn announce(id: &str, ip: [u8; 4], version: &str) -> Vec<u8> {
    let text = json!({"ip": std::net::Ipv4Addr::from(ip).to_string(), "gwId": id, "active": 2, "encrypt": true, "productKey": "keyx", "version": version}).to_string();
    let v = if version == "3.5" { Version::V35 } else { Version::V33 };
    let datagram = local::pack(v, &local::UDP_KEY, 0, 0x13, text.as_bytes(), Some(0), [3; 12]);
    [&ip[..], &datagram].concat()
}

/// The subscription to the announces of 6667.
fn announces() -> u32 {
    testing::subscribed().iter().position(|u| u == "udp://0.0.0.0:6667").expect("listened") as u32 + 1
}

fn lan_source() -> Tuya {
    source("lan", "eu1700000000lan")
}

#[test]
fn the_frames_of_each_version_go_both_ways() {
    let key: [u8; 16] = KEY.as_bytes().try_into().unwrap();
    for v in [Version::V33, Version::V34, Version::V35] {
        let frame = local::pack(v, &key, 5, local::CONTROL_NEW, br#"{"dps":{"1":true}}"#, Some(0), [1; 12]);
        let mut stream = [b"noise".to_vec(), frame.clone(), frame[..10].to_vec()].concat();
        let whole = local::next_frame(&mut stream).unwrap();
        assert_eq!(whole, frame, "{v:?}");
        assert!(local::next_frame(&mut stream).is_none(), "the rest has not come yet");
        let f = local::open(v, &key, &whole).unwrap();
        assert_eq!((f.seq, f.cmd, f.payload.as_slice()), (5, local::CONTROL_NEW, br#"{"dps":{"1":true}}"#.as_slice()), "{v:?}");
        // Another key: refused, never read as garbage.
        assert!(local::open(v, b"fedcba9876543210", &whole).is_none(), "{v:?}");
    }
    // A negotiation frame is binary: a nonce and an HMAC that may end with a zero byte, kept whole.
    let binary: Vec<u8> = (1..=47).chain([0]).collect();
    for v in [Version::V34, Version::V35] {
        let frame = local::pack(v, &key, 6, local::NEG_RESPONSE, &binary, Some(0), [2; 12]);
        assert_eq!(local::open(v, &key, &frame).unwrap().payload, binary, "{v:?}");
    }
    assert_eq!(crypto::crc32(b"123456789"), 0xCBF4_3926);
    let a = local::announce(&announce("lp1", PLUG_IP, "3.4")[4..]).unwrap();
    assert_eq!((a.id.as_str(), a.ip.as_str(), a.version.as_str()), ("lp1", "192.168.1.50", "3.4"));
    assert_eq!(local::announce(&announce("lb1", BULB_IP, "3.5")[4..]).unwrap().version, "3.5");
    // The colours, as the device keeps them and as the cloud gives them.
    assert_eq!(local::colour_from_hex("007803e801f4"), Some(json!({"h": 120, "s": 1000, "v": 500})));
    assert_eq!(local::colour_to_hex(&json!({"h": 120, "s": 1000, "v": 500}), true).as_deref(), Some("007803e801f4"));
    assert_eq!(local::colour_to_hex(&json!({"h": 0, "s": 255, "v": 255}), false).as_deref(), Some("ff00000000ffff"));
}

#[test]
fn a_device_heard_is_read_and_driven_on_the_local_network() {
    for version in [Version::V33, Version::V34, Version::V35] {
        let posted = cloud(vec![("lan", "s3cret", lan_home())]);
        let devices =
            lan(vec![(PLUG_IP, Fake::new(version, json!({"1": false, "19": 523}))), (BULB_IP, Fake::new(version, json!({"20": true, "21": "colour", "24": "007803e801f4"})))]);
        let t = lan_source();
        t.describe().unwrap();
        // Not heard yet: the cloud's word.
        let states = testing::check(&t, MANIFEST);
        assert_eq!(states["lp1"]["on"], json!(true), "{version:?}");
        t.on_message(announces(), &announce("lp1", PLUG_IP, version.name())).unwrap();
        t.on_message(announces(), &announce("lb1", BULB_IP, version.name())).unwrap();
        // Heard: the device's own word.
        let states = testing::check(&t, MANIFEST);
        assert_eq!(states["lp1"]["on"], json!(false), "{version:?}");
        assert_eq!(states["lp1"]["power"], json!(52.3), "{version:?}");
        assert_eq!(states["lb1"]["mode"], json!("color"), "{version:?}");
        assert_eq!(states["lb1"]["color"], json!("#00ff00"), "{version:?}");
        assert!(testing::subscribed().contains(&"tcp://192.168.1.50:6668".to_string()));
        // Orders go to the device, not to the cloud; what it says back is read.
        t.act("lp1", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
        t.act("lb1", "light", "set", &params(json!({"color": "#ff0000"}))).unwrap();
        let d = devices.borrow();
        assert_eq!(d["192.168.1.50"].orders, vec![json!({"1": true})], "{version:?}");
        assert_eq!(d["192.168.1.51"].orders.last().unwrap()["24"], json!("000003e801f4"), "{version:?}: red, at the brightness it had");
        drop(d);
        assert!(posted.borrow().is_empty(), "{version:?}: nothing through the cloud");
        // The device never heard still goes through the cloud.
        t.act("far1", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
        assert_eq!(posted.borrow().len(), 1);
        let states = testing::check(&t, MANIFEST);
        assert_eq!(states["lp1"]["on"], json!(true), "{version:?}");
    }
}

#[test]
fn a_device_that_wants_its_data_points_listed() {
    cloud(vec![("lan", "s3cret", lan_home())]);
    let mut plug = Fake::new(Version::V33, json!({"1": false, "19": 10}));
    plug.device22 = true;
    lan(vec![(PLUG_IP, plug)]);
    let t = lan_source();
    t.describe().unwrap();
    t.on_message(announces(), &announce("lp1", PLUG_IP, "3.3")).unwrap();
    assert_eq!(testing::check(&t, MANIFEST)["lp1"]["on"], json!(false));
}

#[test]
fn the_wrong_key_falls_back_on_the_cloud() {
    let posted = cloud(vec![("lan", "s3cret", lan_home())]);
    let mut plug = Fake::new(Version::V34, json!({"1": false}));
    plug.key = *b"another-key-0000";
    lan(vec![(PLUG_IP, plug)]);
    let t = lan_source();
    t.describe().unwrap();
    t.on_message(announces(), &announce("lp1", PLUG_IP, "3.4")).unwrap();
    assert_eq!(testing::check(&t, MANIFEST)["lp1"]["on"], json!(true), "the cloud's word");
    t.act("lp1", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(posted.borrow().len(), 1);
}

#[test]
fn without_the_cloud_the_devices_heard_still_answer() {
    cloud(vec![("lan", "s3cret", lan_home())]);
    lan(vec![(PLUG_IP, Fake::new(Version::V34, json!({"1": false}))), (BULB_IP, Fake::new(Version::V35, json!({"20": true, "21": "white", "22": 1000})))]);
    let t = lan_source();
    t.describe().unwrap();
    t.on_message(announces(), &announce("lp1", PLUG_IP, "3.4")).unwrap();
    t.on_message(announces(), &announce("lb1", BULB_IP, "3.5")).unwrap();
    testing::check(&t, MANIFEST);
    // The cloud goes down.
    testing::respond("GET", "/v1.0/users/eu1700000000lan/devices", |_, _| answer(503, b"{}".to_vec()));
    let states = testing::check(&t, MANIFEST);
    assert_eq!(states["lp1"]["on"], json!(false));
    assert_eq!(states["lb1"]["brightness"], json!(100));
    assert!(!states.contains_key("far1"), "unknown without the cloud: unavailable");
    // Where each was heard is kept for the next start.
    assert_eq!(host::store_get("lan:lp1").as_deref(), Some(b"192.168.1.50 3.4".as_slice()));
}

#[test]
fn a_device_of_another_installation_heard_is_left_alone() {
    // Two homes on the same network: each source knows its own devices only.
    let mut other = lan_home();
    other.uid = "eu1700000000oth";
    other.devices.retain(|(d, _)| d["id"] == "far1");
    cloud(vec![("lan", "s3cret", lan_home()), ("oth", "s3cret", other)]);
    let devices = lan(vec![(PLUG_IP, Fake::new(Version::V34, json!({"1": false})))]);
    let theirs = source("oth", "eu1700000000oth");
    theirs.describe().unwrap();
    theirs.on_message(announces(), &announce("lp1", PLUG_IP, "3.4")).unwrap();
    let states = testing::check(&theirs, MANIFEST);
    assert!(!states.contains_key("lp1"));
    assert!(!testing::subscribed().iter().any(|u| u.starts_with("tcp://")), "never connected to another's device");
    assert!(theirs.diagnostic().unwrap()["devices"].as_array().unwrap().iter().all(|d| d["local"].is_null()));
    assert!(host::store_get("lan:lp1").is_none());
    assert!(devices.borrow()["192.168.1.50"].orders.is_empty());
    let diag = theirs.diagnostic().unwrap().to_string();
    assert!(!diag.contains(KEY), "the local key stays out of the diagnostic");
}
