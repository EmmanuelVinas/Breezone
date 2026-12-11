use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::collections::HashMap;
use std::rc::Rc;

const TOKEN: &str = "00112233445566778899aabbccddeeff";
const OTHER_TOKEN: &str = "ffeeddccbbaa99887766554433221100";

/// A specification as miot-spec.org gives it, of the services listed.
fn spec(services: Value) -> Value {
    json!({"type": "urn:miot-spec-v2:device:test:0000A000:test:1", "services": services})
}

fn prop(iid: i64, name: &str, format: &str, extra: Value) -> Value {
    let mut p = json!({"iid": iid, "type": format!("urn:miot-spec-v2:property:{name}:00000001:test:1"), "format": format, "access": ["read", "write", "notify"]});
    if let Value::Object(m) = extra {
        p.as_object_mut().unwrap().extend(m);
    }
    p
}

fn service(iid: i64, name: &str, props: Vec<Value>) -> Value {
    json!({"iid": iid, "type": format!("urn:miot-spec-v2:service:{name}:00007801:test:1"), "properties": props})
}

fn plug_spec() -> Value {
    spec(json!([
        service(1, "device-information", vec![prop(1, "manufacturer", "string", json!({}))]),
        service(2, "switch", vec![prop(1, "on", "bool", json!({})), prop(3, "fault", "uint8", json!({}))]),
        service(11, "power-consumption", vec![prop(2, "electric-power", "float", json!({"unit": "watt", "value-range": [0, 10000, 1]}))]),
        service(12, "on-off-count", vec![prop(2, "temperature", "uint8", json!({"unit": "celsius"}))]),
    ]))
}

fn light_spec() -> Value {
    spec(json!([service(
        2,
        "light",
        vec![
            prop(1, "on", "bool", json!({})),
            prop(2, "brightness", "uint8", json!({"unit": "percentage", "value-range": [1, 100, 1]})),
            prop(3, "color", "uint32", json!({"unit": "rgb", "value-range": [1, 16777215, 1]})),
            prop(4, "color-temperature", "uint32", json!({"unit": "kelvin", "value-range": [1700, 6500, 1]})),
        ]
    )]))
}

fn fan_spec() -> Value {
    spec(json!([
        service(
            2,
            "fan",
            vec![
                prop(1, "on", "bool", json!({})),
                prop(2, "horizontal-swing", "bool", json!({})),
                prop(3, "mode", "uint8", json!({"value-list": [{"value": 0, "description": "Natural Wind"}, {"value": 1, "description": "Straight Wind"}]})),
                prop(
                    4,
                    "fan-level",
                    "uint8",
                    json!({"value-list": [{"value": 1, "description": "Level1"}, {"value": 2, "description": "Level2"}, {"value": 3, "description": "Level3"}, {"value": 4, "description": "Level4"}]})
                ),
                prop(6, "fan-level", "uint8", json!({"value-range": [1, 100, 1]})),
            ]
        ),
        service(
            3,
            "environment",
            vec![
                prop(1, "temperature", "float", json!({"unit": "celsius"})),
                prop(2, "relative-humidity", "uint8", json!({"unit": "percentage"})),
                prop(3, "pm2.5-density", "float", json!({}))
            ]
        ),
        service(4, "battery", vec![prop(1, "battery-level", "uint8", json!({"unit": "percentage"}))]),
    ]))
}

fn curtain_spec() -> Value {
    spec(json!([service(
        2,
        "curtain",
        vec![
            prop(
                2,
                "motor-control",
                "uint8",
                json!({"value-list": [{"value": 0, "description": "Pause"}, {"value": 1, "description": "Open"}, {"value": 2, "description": "Close"}]})
            ),
            prop(3, "current-position", "uint8", json!({"unit": "percentage", "value-range": [0, 100, 1]})),
            prop(
                6,
                "status",
                "uint8",
                json!({"value-list": [{"value": 0, "description": "Stopped"}, {"value": 1, "description": "Opening"}, {"value": 2, "description": "Closing"}]})
            ),
            prop(7, "target-position", "uint8", json!({"unit": "percentage", "value-range": [0, 100, 1]})),
        ]
    )]))
}

/// A Xiaomi device on the bench: its id, token and model, and its properties by (siid, piid).
#[derive(Clone)]
struct Fake {
    did: u32,
    token: &'static str,
    model: &'static str,
    values: Rc<RefCell<HashMap<(i64, i64), Value>>>,
    asked: Rc<RefCell<Vec<Value>>>,
}

impl Fake {
    fn new(did: u32, token: &'static str, model: &'static str, values: &[((i64, i64), Value)]) -> Fake {
        Fake { did, token, model, values: Rc::new(RefCell::new(values.iter().cloned().collect())), asked: Rc::default() }
    }

    fn answer(&self, data: &[u8]) -> Vec<Vec<u8>> {
        let token = token_bytes(self.token).unwrap();
        if data == hello() {
            let mut h = hello().to_vec();
            h[4..8].copy_from_slice(&[0; 4]);
            h[8..12].copy_from_slice(&self.did.to_be_bytes());
            h[12..16].copy_from_slice(&1000u32.to_be_bytes());
            return vec![h];
        }
        let Some(m) = open_packet(&token, data) else {
            // Another token: the device answers with what the sender cannot read.
            return vec![packet(&token, self.did, 1001, b"{\"id\":0,\"result\":[]}")];
        };
        self.asked.borrow_mut().push(m.clone());
        let result = match m["method"].as_str().unwrap() {
            "miIO.info" => json!({"model": self.model, "fw_ver": "2.1.4", "mac": "AA:BB:CC:00:11:22"}),
            "get_properties" => json!(m["params"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    let key = (p["siid"].as_i64().unwrap(), p["piid"].as_i64().unwrap());
                    match self.values.borrow().get(&key) {
                        Some(v) => json!({"did": p["did"], "siid": key.0, "piid": key.1, "code": 0, "value": v}),
                        None => json!({"did": p["did"], "siid": key.0, "piid": key.1, "code": -4004}),
                    }
                })
                .collect::<Vec<_>>()),
            "set_properties" => json!(m["params"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    let key = (p["siid"].as_i64().unwrap(), p["piid"].as_i64().unwrap());
                    self.values.borrow_mut().insert(key, p["value"].clone());
                    json!({"did": p["did"], "siid": key.0, "piid": key.1, "code": 0})
                })
                .collect::<Vec<_>>()),
            _ => return vec![packet(&token, self.did, 1001, json!({"id": m["id"], "error": {"code": -9999, "message": "unknown method"}}).to_string().as_bytes())],
        };
        // Some devices end their JSON with a zero byte.
        let mut body = json!({"id": m["id"], "result": result}).to_string().into_bytes();
        body.push(0);
        vec![packet(&token, self.did, 1001, &body)]
    }
}

/// The devices of the bench, by address.
fn bench(devices: Vec<(&'static str, Fake)>) {
    testing::answer_sent(move |sub, data| {
        let url = testing::subscribed().get(sub as usize - 1).cloned().unwrap_or_default();
        devices.iter().find(|(ip, _)| url.contains(&format!("//{ip}:"))).map(|(_, f)| f.answer(data)).unwrap_or_default()
    });
}

fn spec_at(urn_part: &'static str, s: Value) {
    testing::respond("GET", &format!("instance?type=urn:miot-spec-v2:device:{urn_part}"), move |_, _| Answer { status: 200, headers: vec![], body: s.to_string().into_bytes() });
}

fn with_account(devices: Value) {
    testing::account("xiaomi_cloud", &json!({"password_md5": "X", "devices": devices}));
}

fn open(host: &str, extra: Value) -> Xiaomi {
    let mut config = json!({"host": host});
    if let Value::Object(m) = extra {
        config.as_object_mut().unwrap().extend(m);
    }
    Xiaomi::open(config, None).unwrap()
}

fn state<'a>(read: &'a [(String, State)], reference: &str) -> &'a State {
    &read.iter().find(|(r, _)| r == reference).unwrap_or_else(|| panic!("{reference} in {read:?}")).1
}

#[test]
fn a_message_is_the_one_of_python_miio() {
    // From python-miio: the key and the IV of a token, and its checksum.
    let token = token_bytes(TOKEN).unwrap();
    let (key, iv) = cipher(&token);
    assert_eq!(key, md5(&[&token]));
    assert_eq!(iv, md5(&[&key, &token]));
    let p = packet(&token, 0x0102_0304, 7, br#"{"id":1,"method":"miIO.info","params":[]}"#);
    assert_eq!(&p[..4], &[0x21, 0x31, 0x00, p.len() as u8]);
    assert_eq!(header(&p), Some((0x0102_0304, 7)));
    assert_eq!(open_packet(&token, &p).unwrap()["method"], json!("miIO.info"));
    assert!(open_packet(&token_bytes(OTHER_TOKEN).unwrap(), &p).is_none(), "another token does not open it");
    assert!(token_bytes("short").is_none());
}

#[test]
fn a_plug_with_its_power_read_and_driven() {
    testing::reset();
    let plug = Fake::new(123456789, TOKEN, "cuco.plug.v3", &[((2, 1), json!(true)), ((11, 2), json!(37.46)), ((12, 2), json!(41))]);
    bench(vec![("192.168.1.20", plug.clone())]);
    with_account(json!({"123456789": {"name": "Prise du salon", "model": "cuco.plug.v3", "token": TOKEN, "spec_type": "urn:miot-spec-v2:device:outlet:0000A002:cuco-v3:2"}}));
    spec_at("outlet:0000A002:cuco-v3:2", plug_spec());
    let x = open("192.168.1.20", json!({}));
    let d = x.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("123456789"));
    assert_eq!(d.model, "Xiaomi cuco.plug.v3");
    assert_eq!(d.devices.len(), 1, "the temperature of the plug's chip is not a sensor of the room: {:?}", d.devices);
    assert_eq!((d.devices[0].name.as_str(), d.devices[0].traits.clone()), ("Prise du salon", vec!["switch.relay@1".to_string(), "energy.power@1".to_string()]));
    let r = x.read().unwrap();
    assert_eq!(state(&r, "switch2")["on"], json!(true));
    assert_eq!(state(&r, "switch2")["power"], json!(37.5));
    x.act("switch2", "switch.relay", "set", &serde_json::from_value(json!({"on": false})).unwrap()).unwrap();
    assert_eq!(plug.values.borrow()[&(2, 1)], json!(false));
    let set = plug.asked.borrow().iter().find(|m| m["method"] == "set_properties").cloned().unwrap();
    assert_eq!(set["params"][0]["did"], json!("123456789"));
    // The specification is asked once, then kept.
    assert_eq!(testing::requests().iter().filter(|r| r.contains("miot-spec.org")).count(), 1);
}

#[test]
fn a_light_in_white_and_in_colour() {
    testing::reset();
    let lamp = Fake::new(42, TOKEN, "yeelink.light.color1", &[((2, 1), json!(true)), ((2, 2), json!(50)), ((2, 3), json!(0xff8000)), ((2, 4), json!(2700))]);
    bench(vec![("192.168.1.30", lamp.clone())]);
    with_account(json!({"42": {"name": "Lampe", "token": TOKEN, "spec_type": "urn:miot-spec-v2:device:light:0000A001:yeelink-color1:1"}}));
    spec_at("light:0000A001:yeelink-color1:1", light_spec());
    let x = open("192.168.1.30", json!({}));
    let r = x.read().unwrap();
    let s = state(&r, "light2");
    assert_eq!((s["brightness"].clone(), s["color"].clone(), s["color_temp"].clone()), (json!(50), json!("#ff8000"), json!(2700)));
    assert_eq!((s["color_temp_min"].clone(), s["color_temp_max"].clone()), (json!(1700), json!(6500)));
    x.act("light2", "light", "set", &serde_json::from_value(json!({"brightness": 100, "color": "#00ff00"})).unwrap()).unwrap();
    let v = lamp.values.borrow().clone();
    assert_eq!((v[&(2, 1)].clone(), v[&(2, 2)].clone(), v[&(2, 3)].clone()), (json!(true), json!(100), json!(0x00ff00)));
    x.act("light2", "light", "set", &serde_json::from_value(json!({"color_temp": 9000})).unwrap()).unwrap();
    assert_eq!(lamp.values.borrow()[&(2, 4)], json!(6500), "kept in its range");
}

#[test]
fn a_fan_with_its_presets_and_sensors() {
    testing::reset();
    let fan = Fake::new(
        77,
        TOKEN,
        "dmaker.fan.p5",
        &[
            ((2, 1), json!(true)),
            ((2, 2), json!(false)),
            ((2, 3), json!(1)),
            ((2, 6), json!(40)),
            ((3, 1), json!(21.34)),
            ((3, 2), json!(48)),
            ((3, 3), json!(12)),
            ((4, 1), json!(90)),
        ],
    );
    bench(vec![("192.168.1.40", fan.clone())]);
    with_account(json!({"77": {"token": TOKEN}}));
    // The account does not say its specification: miot-spec.org's list does, by its model.
    testing::respond("GET", "instances?status=released", |_, _| {
        let list = json!({"instances": [
            {"model": "dmaker.fan.p5", "version": 1, "type": "urn:miot-spec-v2:device:fan:0000A005:dmaker-p5:1"},
            {"model": "dmaker.fan.p5", "version": 2, "type": "urn:miot-spec-v2:device:fan:0000A005:dmaker-p5:2"},
            {"model": "zhimi.fan.za4", "version": 1, "type": "urn:miot-spec-v2:device:fan:0000A005:zhimi-za4:1"}
        ]});
        Answer { status: 200, headers: vec![], body: list.to_string().into_bytes() }
    });
    spec_at("fan:0000A005:dmaker-p5:2", fan_spec());
    let x = open("192.168.1.40", json!({}));
    let d = x.describe().unwrap();
    let names: Vec<&str> = d.devices.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["Xiaomi dmaker.fan.p5", "Xiaomi dmaker.fan.p5 – capteurs", "Xiaomi dmaker.fan.p5 – PM2,5"]);
    let r = x.read().unwrap();
    let f = state(&r, "fan2");
    assert_eq!((f["speed"].clone(), f["preset"].clone(), f["oscillating"].clone()), (json!(40), json!("Straight Wind"), json!(false)));
    assert_eq!(f["presets"], json!(["Natural Wind", "Straight Wind"]));
    let e = state(&r, "environment");
    assert_eq!((e["temperature"].clone(), e["humidity"].clone(), e["battery"].clone()), (json!(21.3), json!(48.0), json!(90.0)));
    assert_eq!(state(&r, "pm25")["value"], json!(12.0));
    x.act("fan2", "fan", "set", &serde_json::from_value(json!({"speed": 100, "preset": "natural wind", "oscillating": true})).unwrap()).unwrap();
    let v = fan.values.borrow().clone();
    assert_eq!((v[&(2, 6)].clone(), v[&(2, 3)].clone(), v[&(2, 2)].clone()), (json!(100), json!(0), json!(true)));
    x.act("fan2", "fan", "set", &serde_json::from_value(json!({"on": false})).unwrap()).unwrap();
    assert_eq!(fan.values.borrow()[&(2, 1)], json!(false));
    assert!(matches!(x.act("fan2", "fan", "set", &serde_json::from_value(json!({"preset": "Turbo"})).unwrap()), Err(Error::Invalid(_))));
    // The model's specification is looked up once.
    assert_eq!(host::store_get("urn:dmaker.fan.p5"), Some(b"urn:miot-spec-v2:device:fan:0000A005:dmaker-p5:2".to_vec()));
}

#[test]
fn a_curtain_set_and_stopped() {
    testing::reset();
    let curtain = Fake::new(88, TOKEN, "lumi.curtain.hagl05", &[((2, 3), json!(30)), ((2, 6), json!(1)), ((2, 7), json!(80))]);
    bench(vec![("192.168.1.50", curtain.clone())]);
    // A token given in the form, without account.
    spec_at("curtain", curtain_spec());
    testing::respond("GET", "instances?status=released", |_, _| Answer {
        status: 200,
        headers: vec![],
        body: json!({"instances": [{"model": "lumi.curtain.hagl05", "version": 1, "type": "urn:miot-spec-v2:device:curtain:0000A00C:lumi-hagl05:1"}]}).to_string().into_bytes(),
    });
    let x = Xiaomi::open(json!({"host": "192.168.1.50"}), Some(json!({"token": TOKEN}))).unwrap();
    let r = x.read().unwrap();
    let s = state(&r, "cover2");
    assert_eq!((s["position"].clone(), s["target"].clone(), s["moving"].clone(), s["stoppable"].clone()), (json!(30), json!(80), json!("opening"), json!(true)));
    x.act("cover2", "cover.position", "set", &serde_json::from_value(json!({"position": 10})).unwrap()).unwrap();
    assert_eq!(curtain.values.borrow()[&(2, 7)], json!(10));
    x.act("cover2", "cover.position", "stop", &State::new()).unwrap();
    assert_eq!(curtain.values.borrow()[&(2, 2)], json!(0));
}

#[test]
fn without_the_token_it_says_where_to_get_it() {
    testing::reset();
    bench(vec![("192.168.1.20", Fake::new(5, TOKEN, "cuco.plug.v3", &[]))]);
    let x = open("192.168.1.20", json!({}));
    assert!(matches!(x.describe(), Err(Error::Invalid(m)) if m.contains("compte Xiaomi")));
    assert!(Xiaomi::open(json!({"host": "192.168.1.20"}), Some(json!({"token": "abc"}))).is_err());
}

#[test]
fn another_device_at_its_address_is_not_taken_for_it() {
    testing::reset();
    bench(vec![("192.168.1.20", Fake::new(5, TOKEN, "cuco.plug.v3", &[]))]);
    with_account(json!({"5": {"token": TOKEN}}));
    let x = open("192.168.1.20", json!({"device_id": "6"}));
    assert!(matches!(x.describe(), Err(Error::Unreachable(m)) if m.contains("address changed")));
}

#[test]
fn found_by_the_network_search() {
    testing::reset();
    let mut reply = hello().to_vec();
    reply[4..8].copy_from_slice(&[0; 4]);
    reply[8..12].copy_from_slice(&123456789u32.to_be_bytes());
    let hex: String = reply.iter().map(|b| format!("{b:02x}")).collect();
    let announced = json!({"udp": {"port": PORT, "reply": hex}});
    let f = Xiaomi::identify("192.168.1.20", Some(&announced)).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref()), ("Xiaomi", Some("123456789")));
    with_account(json!({"123456789": {"name": "Prise du salon", "model": "cuco.plug.v3", "mac": "AA:BB:CC:00:11:22"}}));
    let f = Xiaomi::identify("192.168.1.20", Some(&announced)).unwrap();
    assert_eq!((f.model.as_str(), f.note.as_deref(), f.mac.as_deref()), ("Xiaomi cuco.plug.v3", Some("« Prise du salon »"), Some("aa:bb:cc:00:11:22")));
    // Our own hello, heard back, is no device.
    let ours: String = hello().iter().map(|b| format!("{b:02x}")).collect();
    assert!(Xiaomi::identify("192.168.1.20", Some(&json!({"udp": {"port": PORT, "reply": ours}}))).is_none());
    assert!(Xiaomi::identify("192.168.1.20", None).is_none());
}

/// Two homes (two installations), each with its Xiaomi account: each device is spoken to with the
/// token of its own account, gets the name of its own, and the other's token never opens it.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    let mine = Fake::new(1, TOKEN, "cuco.plug.v3", &[((2, 1), json!(true))]);
    let theirs = Fake::new(2, OTHER_TOKEN, "cuco.plug.v3", &[((2, 1), json!(false))]);
    bench(vec![("10.0.0.5", mine.clone()), ("10.1.0.5", theirs.clone())]);
    spec_at("outlet", plug_spec());
    let urn = "urn:miot-spec-v2:device:outlet:0000A002:cuco-v3:2";

    with_account(json!({"1": {"name": "Lampe du salon", "token": TOKEN, "spec_type": urn}}));
    assert_eq!(open("10.0.0.5", json!({})).describe().unwrap().devices[0].name, "Lampe du salon");
    assert!(open("10.1.0.5", json!({})).describe().is_err(), "the other home's device is not in our account");
    // Even its token typed by mistake for the other device does not open it.
    let wrong = Xiaomi::open(json!({"host": "10.1.0.5"}), Some(json!({"token": TOKEN}))).unwrap();
    assert!(matches!(wrong.read(), Err(Error::Invalid(_))));

    with_account(json!({"2": {"name": "Prise du garage", "token": OTHER_TOKEN, "spec_type": urn}}));
    let t = open("10.1.0.5", json!({}));
    assert_eq!(t.describe().unwrap().devices[0].name, "Prise du garage", "never the name from the other account");
    let diag = t.diagnostic().unwrap().to_string();
    assert!(!diag.contains(OTHER_TOKEN) && !diag.contains(TOKEN), "no token in the diagnostic");
    assert!(!mine.asked.borrow().iter().any(|m| m["method"] == "set_properties"));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["requires"]["accounts"], json!(["xiaomi_cloud"]));
    assert_eq!(m["discovery"]["udp"][0]["hello"].as_str().unwrap(), hello().iter().map(|b| format!("{b:02x}")).collect::<String>());
}
