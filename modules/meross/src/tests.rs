use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::cell::RefCell;
use std::rc::Rc;

const KEY: &str = "0123456789abcdef0123456789abcdef";
const UUID: &str = "2112345678901234567890abcdef0123";
const MAC: &str = "48:e1:e9:aa:bb:cc";

#[test]
fn the_encryption_is_the_one_of_the_app() {
    // Computed with OpenSSL (AES-256-CBC, no padding) from the formula of meross_lan.
    let k = cipher_key(UUID, KEY, MAC).unwrap();
    assert_eq!(std::str::from_utf8(&k).unwrap(), "fa5437732e9fdfdf11b1387d9d348dc4");
    let text = r#"{"header":{"method":"GET"},"payload":{}}"#;
    assert_eq!(encrypt(&k, text), "JND9kfsVhdG57OO9wXtd0E4cSfSUvGKkCSVmdSVGQchunJyOxw27kcr6OD3V7TfQ");
    assert_eq!(decrypt(&k, encrypt(&k, text).as_bytes()).as_deref(), Some(text));
    // A text that fills its last block gets a whole block of zeros, as the app does.
    assert_eq!(STANDARD.decode(encrypt(&k, "0123456789abcdef")).unwrap().len(), 32);
}

#[test]
fn a_message_is_signed_with_the_key() {
    let m = message("Appliance.System.All", "GET", json!({}), KEY, 1_700_000_000);
    let h = &m["header"];
    let id = h["messageId"].as_str().unwrap();
    assert_eq!(id.len(), 32);
    assert_eq!(h["sign"], json!(md5_hex(&format!("{id}{KEY}1700000000"))));
    assert_eq!((h["payloadVersion"].clone(), h["timestamp"].clone()), (json!(1), json!(1_700_000_000)));
}

#[test]
fn the_white_of_a_light_in_kelvin() {
    assert_eq!((kelvin(1), kelvin(100), kelvin(50)), (2700, 6500, 4580));
    assert_eq!((native(2700), native(6500), native(1000), native(4580)), (1, 100, 1, 50));
}

/// A Meross device: it checks the signature of each message with its key, answers in clear or
/// encrypted as the real ones do, and keeps its state.
#[derive(Clone)]
struct Fake {
    kind: &'static str,
    uuid: &'static str,
    key: &'static str,
    encrypted: bool,
    abilities: Value,
    digest: Rc<RefCell<Value>>,
    shutter: Rc<RefCell<(i64, i64)>>,
    sets: Rc<RefCell<Vec<(String, Value)>>>,
}

impl Fake {
    fn new(kind: &'static str, abilities: &[&str], digest: Value) -> Fake {
        let abilities: serde_json::Map<String, Value> = abilities.iter().map(|a| (a.to_string(), json!({}))).collect();
        Fake {
            kind,
            uuid: UUID,
            key: KEY,
            encrypted: false,
            abilities: Value::Object(abilities),
            digest: Rc::new(RefCell::new(digest)),
            shutter: Rc::new(RefCell::new((40, 0))),
            sets: Rc::default(),
        }
    }

    fn answer(&self, body: &[u8]) -> Answer {
        let k = cipher_key(self.uuid, self.key, MAC).unwrap();
        let (text, was_encrypted) = match serde_json::from_slice::<Value>(body) {
            Ok(v) => (v, false),
            Err(_) => (serde_json::from_str(&decrypt(&k, body).expect("encrypted with the device's key")).unwrap(), true),
        };
        let h = &text["header"];
        let ns = h["namespace"].as_str().unwrap().to_string();
        let signed = h["sign"] == json!(md5_hex(&format!("{}{}{}", h["messageId"].as_str().unwrap(), self.key, h["timestamp"])));
        let reply = |method: &str, payload: Value| {
            let v = json!({"header": {"messageId": h["messageId"], "namespace": ns, "method": method, "sign": "x", "timestamp": 1}, "payload": payload}).to_string();
            let body = if was_encrypted { encrypt(&k, &v).into_bytes() } else { v.into_bytes() };
            Answer { status: 200, headers: vec![], body }
        };
        if !signed {
            return reply("ERROR", json!({"error": {"code": 5000, "detail": "sign error"}}));
        }
        let in_clear = ["Appliance.System.All", "Appliance.System.Ability"].contains(&ns.as_str());
        if self.encrypted && !was_encrypted && !in_clear {
            return Answer { status: 200, headers: vec![], body: b"garbage".to_vec() };
        }
        let p = &text["payload"];
        match (ns.as_str(), h["method"].as_str().unwrap()) {
            ("Appliance.System.All", "GET") => reply(
                "GETACK",
                json!({"all": {"system": {"hardware": {"type": self.kind, "uuid": self.uuid, "macAddress": MAC}, "firmware": {"version": "6.1.8"}}, "digest": self.digest.borrow().clone()}}),
            ),
            ("Appliance.System.Ability", "GET") => {
                let mut ab = self.abilities.clone();
                if self.encrypted {
                    ab["Appliance.Encrypt.ECDHE"] = json!({});
                }
                reply("GETACK", json!({"ability": ab}))
            }
            ("Appliance.Control.Electricity", "GET") => reply("GETACK", json!({"electricity": {"channel": 0, "power": 123_456, "voltage": 2301, "current": 537}})),
            ("Appliance.Control.ToggleX", "SET") => {
                let t = &p["togglex"];
                let mut d = self.digest.borrow_mut();
                for x in d["togglex"].as_array_mut().unwrap() {
                    if x["channel"] == t["channel"] {
                        x["onoff"] = t["onoff"].clone();
                    }
                }
                self.sets.borrow_mut().push((ns.clone(), p.clone()));
                reply("SETACK", json!({}))
            }
            ("Appliance.RollerShutter.Position", "GET") => reply("GETACK", json!({"position": [{"channel": 0, "position": self.shutter.borrow().0}]})),
            ("Appliance.RollerShutter.State", "GET") => reply("GETACK", json!({"state": [{"channel": 0, "state": self.shutter.borrow().1}]})),
            (_, "SET") => {
                self.sets.borrow_mut().push((ns.clone(), p.clone()));
                reply("SETACK", json!({}))
            }
            _ => reply("ERROR", json!({"error": {"code": 5001}})),
        }
    }

    fn at(self, host: &str) -> Fake {
        let me = self.clone();
        testing::respond("POST", &format!("http://{host}/config"), move |_, body| me.answer(body));
        self
    }
}

fn plug_digest() -> Value {
    json!({"togglex": [{"channel": 0, "onoff": 1, "lmTime": 0}]})
}

fn open(host: &str, extra: Value) -> Meross {
    let mut config = json!({"host": host});
    for (k, v) in extra.as_object().unwrap() {
        config[k] = v.clone();
    }
    Meross::open(config, None).unwrap()
}

fn with_account(key: &str) {
    testing::account("meross_cloud", &json!({"key": key, "devices": {UUID: {"name": "Lampe du salon", "channels": [""]}}}));
}

#[test]
fn a_plug_with_its_power_read_and_driven() {
    testing::reset();
    with_account(KEY);
    let fake = Fake::new("mss310", &["Appliance.Control.ToggleX", "Appliance.Control.Electricity"], plug_digest()).at("10.0.0.5");
    let m = open("10.0.0.5", json!({"device_id": UUID}));
    let d = m.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.firmware.as_deref()), ("Meross MSS310", Some(UUID), Some("6.1.8")));
    assert_eq!(d.devices.len(), 1);
    assert_eq!((d.devices[0].name.as_str(), d.devices[0].traits.clone()), ("Lampe du salon", vec!["switch.relay@1".to_string(), "energy.power@1".to_string()]));
    let s = m.read().unwrap();
    assert_eq!(s[0].0, "ch0");
    assert_eq!(Value::Object(s[0].1.clone()), json!({"on": true, "power": 123.5, "voltage": 230.1, "current": 0.54}), "mW, tenths of a volt, mA");
    m.act("ch0", "switch.relay", "set", &json!({"on": false}).as_object().unwrap().clone()).unwrap();
    assert_eq!(fake.sets.borrow()[0], ("Appliance.Control.ToggleX".to_string(), json!({"togglex": {"channel": 0, "onoff": 0}})));
    assert_eq!(m.read().unwrap()[0].1["on"], json!(false));
    assert_eq!(testing::changed_count(), 1);
}

#[test]
fn an_encrypted_device_is_spoken_to_encrypted() {
    testing::reset();
    with_account(KEY);
    let mut fake = Fake::new("mss315", &["Appliance.Control.ToggleX"], plug_digest());
    fake.encrypted = true;
    let fake = fake.at("10.0.0.6");
    let m = open("10.0.0.6", json!({}));
    m.describe().unwrap();
    m.act("ch0", "switch.relay", "set", &json!({"on": false}).as_object().unwrap().clone()).unwrap();
    assert_eq!(fake.sets.borrow().len(), 1, "the fake took it only encrypted");
    assert_eq!(m.read().unwrap()[0].1["on"], json!(false));
    assert!(m.diagnostic().unwrap()["encrypted"].as_bool().unwrap());
}

#[test]
fn a_power_strip_and_the_names_of_its_outlets() {
    testing::reset();
    testing::account("meross_cloud", &json!({"key": KEY, "devices": {UUID: {"name": "Multiprise", "channels": ["", "Télé", "", "Box"]}}}));
    let digest = json!({"togglex": [{"channel": 0, "onoff": 1}, {"channel": 1, "onoff": 1}, {"channel": 2, "onoff": 0}, {"channel": 3, "onoff": 1}]});
    let fake = Fake::new("mss425f", &["Appliance.Control.ToggleX"], digest).at("10.0.0.7");
    let m = open("10.0.0.7", json!({}));
    let names: Vec<String> = m.describe().unwrap().devices.iter().map(|d| format!("{}={}", d.reference, d.name)).collect();
    assert_eq!(names, ["ch0=Multiprise", "ch1=Télé", "ch2=Multiprise 2", "ch3=Box"]);
    m.act("ch2", "switch.relay", "set", &json!({"on": true}).as_object().unwrap().clone()).unwrap();
    assert_eq!(fake.sets.borrow()[0].1, json!({"togglex": {"channel": 2, "onoff": 1}}));
    let read = m.read().unwrap();
    assert_eq!(read.iter().map(|(_, s)| s["on"].as_bool().unwrap()).collect::<Vec<_>>(), [true, true, true, true]);
}

#[test]
fn a_light_in_white_and_in_colour() {
    testing::reset();
    with_account(KEY);
    let digest = json!({"togglex": [{"channel": 0, "onoff": 1}], "light": {"channel": 0, "capacity": 6, "rgb": 0xff8000, "temperature": 50, "luminance": 70}});
    let mut fake = Fake::new("msl430", &["Appliance.Control.ToggleX", "Appliance.Control.Light"], digest);
    fake.abilities["Appliance.Control.Light"] = json!({"capacity": 7});
    let fake = fake.at("10.0.0.8");
    let m = open("10.0.0.8", json!({}));
    let d = m.describe().unwrap();
    assert_eq!(d.devices.iter().map(|d| d.reference.as_str()).collect::<Vec<_>>(), ["light"], "the relay of a light is the light");
    let s = &m.read().unwrap()[0].1;
    assert_eq!(Value::Object(s.clone()), json!({"on": true, "brightness": 70, "color_temp": 4580, "mode": "white", "color_temp_min": 2700, "color_temp_max": 6500}));
    m.act("light", "light", "set", &json!({"color": "#00ff00", "brightness": 30}).as_object().unwrap().clone()).unwrap();
    m.act("light", "light", "set", &json!({"on": false}).as_object().unwrap().clone()).unwrap();
    let sets = fake.sets.borrow();
    assert_eq!(sets[0], ("Appliance.Control.Light".to_string(), json!({"light": {"channel": 0, "luminance": 30, "rgb": 0x00ff00, "capacity": 5}})));
    assert_eq!(sets[1].1, json!({"togglex": {"channel": 0, "onoff": 1}}), "and turned on by its relay");
    assert_eq!(sets[2].1, json!({"togglex": {"channel": 0, "onoff": 0}}));
}

#[test]
fn a_shutter_and_a_garage_door() {
    testing::reset();
    with_account(KEY);
    let shutter = Fake::new("mrs100", &["Appliance.RollerShutter.Position", "Appliance.RollerShutter.State"], json!({})).at("10.0.0.9");
    *shutter.shutter.borrow_mut() = (40, 2);
    let m = open("10.0.0.9", json!({}));
    assert_eq!(m.describe().unwrap().devices[0].kind, "shutter");
    assert_eq!(Value::Object(m.read().unwrap()[0].1.clone()), json!({"position": 40, "moving": "closing", "stoppable": true}));
    m.act("shutter", "cover.position", "set", &json!({"position": 75}).as_object().unwrap().clone()).unwrap();
    m.act("shutter", "cover.position", "stop", &State::new()).unwrap();
    assert_eq!(shutter.sets.borrow()[0].1, json!({"position": {"channel": 0, "position": 75}}));
    assert_eq!(shutter.sets.borrow()[1].1, json!({"position": {"channel": 0, "position": -1}}));

    let garage = Fake::new("msg100", &["Appliance.GarageDoor.State"], json!({"garageDoor": [{"channel": 1, "open": 1}]})).at("10.0.0.10");
    let g = open("10.0.0.10", json!({}));
    assert_eq!(g.describe().unwrap().devices[0].reference, "garage1");
    assert_eq!(g.read().unwrap()[0].1["position"], json!(100));
    g.act("garage1", "cover.position", "set", &json!({"position": 0}).as_object().unwrap().clone()).unwrap();
    assert_eq!(garage.sets.borrow()[0], ("Appliance.GarageDoor.State".to_string(), json!({"state": {"channel": 1, "open": 0, "uuid": UUID}})));
}

#[test]
fn without_the_key_it_says_where_to_get_it() {
    testing::reset();
    Fake::new("mss310", &["Appliance.Control.ToggleX"], plug_digest()).at("10.0.0.5");
    let m = open("10.0.0.5", json!({}));
    assert!(matches!(m.describe(), Err(Error::Invalid(e)) if e.contains("Comptes et services")));
    // A wrong key: the device refuses it.
    with_account("ffffffffffffffffffffffffffffffff");
    assert!(matches!(m.describe(), Err(Error::Invalid(e)) if e.contains("refuse la clé")));
    // The key of the form goes before the account's.
    let m = Meross::open(json!({"host": "10.0.0.5"}), Some(json!({"key": KEY}))).unwrap();
    assert!(m.describe().is_ok());
}

#[test]
fn another_device_at_its_address_is_not_taken_for_it() {
    testing::reset();
    with_account(KEY);
    Fake::new("mss310", &["Appliance.Control.ToggleX"], plug_digest()).at("10.0.0.5");
    let m = open("10.0.0.5", json!({"device_id": "0000000000000000000000000000ffff"}));
    assert!(matches!(m.read(), Err(Error::Unreachable(e)) if e.contains("address changed")));
}

#[test]
fn found_by_the_network_search_without_its_key() {
    testing::reset();
    Fake::new("mss310", &["Appliance.Control.ToggleX"], plug_digest()).at("10.0.0.5");
    let f = Meross::identify("10.0.0.5", None).unwrap();
    assert_eq!(f.model, "Meross", "the error it answers says only that it is a Meross");
    testing::answer("POST", "http://10.0.0.11/config", 200, "<html>router</html>");
    assert!(Meross::identify("10.0.0.11", None).is_none());
    assert!(Meross::identify("10.0.0.5", Some(&json!({}))).is_none());
}

/// Two homes (two installations), each with its Meross account: each device is spoken to with the
/// key of its own account, gets the names of its own, and refuses the other's.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    let mut other = Fake::new("mss310", &["Appliance.Control.ToggleX"], plug_digest());
    other.uuid = "9999999999999999999999999999abcd";
    other.key = "fedcba9876543210fedcba9876543210";
    other.at("10.1.0.5");
    let mine = Fake::new("mss310", &["Appliance.Control.ToggleX"], plug_digest()).at("10.0.0.5");

    with_account(KEY);
    let m = open("10.0.0.5", json!({"device_id": UUID}));
    assert_eq!(m.describe().unwrap().devices[0].name, "Lampe du salon");
    let theirs = open("10.1.0.5", json!({}));
    assert!(matches!(theirs.describe(), Err(Error::Invalid(_))), "our key does not open the other home's device");

    testing::account("meross_cloud", &json!({"key": "fedcba9876543210fedcba9876543210", "devices": {"9999999999999999999999999999abcd": {"name": "Prise du garage"}}}));
    let t = open("10.1.0.5", json!({}));
    let d = t.describe().unwrap();
    assert_eq!(d.devices[0].name, "Prise du garage", "never the name from the other account");
    assert!(!t.diagnostic().unwrap().to_string().contains("fedcba"), "no key in the diagnostic");
    assert!(mine.sets.borrow().is_empty());
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["requires"]["accounts"], json!(["meross_cloud"]));
}
