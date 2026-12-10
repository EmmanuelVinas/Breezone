use super::*;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::host::Announced;
use breezone_module_sdk::{serde_json, testing};
use std::collections::HashMap;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const APP_ID: &str = "appid0123456789";
const APP_SECRET: &str = "appsecret-of-the-test";
const KEY: &str = "f3c1a3e0-0000-4000-8000-123456789abc";
const PLUG_IP: &str = "192.168.1.60";

fn answer(status: u16, body: Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: body.to_string().into_bytes() }
}

fn header<'a>(headers: &'a [(&str, &str)], name: &str) -> Option<&'a str> {
    headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| *v)
}

/// An account of eWeLink: its login, its region and its devices (`itemData`).
struct Account {
    email: &'static str,
    password: &'static str,
    region: &'static str,
    devices: Vec<Value>,
}

fn home() -> Account {
    Account {
        email: "home@example.com",
        password: "pw",
        region: "eu",
        devices: vec![
            json!({"deviceid": "1000000001", "name": "Bouilloire", "devicekey": KEY, "online": true, "brandName": "SONOFF", "productModel": "POWR2", "extra": {"uiid": 32},
                   "params": {"switch": "on", "power": "1815.20", "voltage": "231.20", "current": "7.85", "sledOnline": "on"}}),
            json!({"deviceid": "1000000002", "name": "Couloir", "devicekey": "key-of-the-t1", "online": true, "extra": {"uiid": 7},
                   "params": {"switches": [{"switch": "on", "outlet": 0}, {"switch": "off", "outlet": 1}, {"switch": "off", "outlet": 2}, {"switch": "off", "outlet": 3}]}}),
            json!({"deviceid": "1000000003", "name": "Cave", "devicekey": "key-of-the-th", "online": true, "extra": {"uiid": 15},
                   "params": {"switch": "off", "currentTemperature": "12.36", "currentHumidity": "71"}}),
            json!({"deviceid": "1000000004", "name": "Salon", "devicekey": "key-of-the-d1", "online": true, "extra": {"uiid": 44},
                   "params": {"switch": "on", "brightness": 40, "mode": 0}}),
            json!({"deviceid": "1000000005", "name": "Porte", "devicekey": "key-of-the-dw2", "online": true, "extra": {"uiid": 102},
                   "params": {"switch": "off", "battery": 2.9}}),
            json!({"deviceid": "1000000006", "name": "Garage", "devicekey": "key-of-the-mini", "online": false, "extra": {"uiid": 1}, "params": {"switch": "off"}}),
        ],
    }
}

fn ok(data: Value) -> Value {
    json!({"error": 0, "msg": "", "data": data})
}

/// eWeLink's cloud for these accounts: the login checks the signature and the region, the list
/// gives each its own devices, the orders are kept (`posted`).
fn cloud(accounts: Vec<Account>) -> Rc<RefCell<Vec<(String, Value)>>> {
    testing::reset();
    let accounts = Rc::new(accounts);
    let posted = Rc::new(RefCell::new(vec![]));
    for region in ["eu", "us", "as"] {
        let a = accounts.clone();
        testing::respond("POST", &format!("https://{region}-apia.coolkit.cc/v2/user/login"), move |headers, body| {
            if header(headers, "X-CK-Appid") != Some(APP_ID) || header(headers, "Authorization") != Some(&format!("Sign {}", cloud::sign(APP_SECRET, body))) {
                return answer(200, json!({"error": 401, "msg": "wrong sign", "data": {}}));
            }
            let b: Value = serde_json::from_slice(body).unwrap();
            let Some(account) = a.iter().find(|x| b["email"] == x.email && b["password"] == x.password) else {
                return answer(200, json!({"error": 10001, "msg": "wrong password", "data": {}}));
            };
            if account.region != region {
                return answer(200, json!({"error": 10004, "msg": "wrong region", "data": {"region": account.region}}));
            }
            answer(200, ok(json!({"at": format!("at-{}", account.email), "rt": "rt", "region": region, "user": {"countryCode": b["countryCode"]}})))
        });
        let a = accounts.clone();
        testing::respond("GET", &format!("https://{region}-apia.coolkit.cc/v2/device/thing"), move |headers, _| {
            let Some(account) = a.iter().find(|x| header(headers, "Authorization") == Some(&format!("Bearer at-{}", x.email))) else {
                return answer(200, json!({"error": 401, "msg": "token invalid", "data": {}}));
            };
            let mut list: Vec<Value> = account.devices.iter().map(|d| json!({"itemType": 1, "itemData": d, "index": 0})).collect();
            list.push(json!({"itemType": 3, "itemData": {"id": "group1", "name": "Groupe"}}));
            answer(200, ok(json!({"thingList": list, "total": list.len()})))
        });
        let p = posted.clone();
        testing::respond("POST", &format!("https://{region}-apia.coolkit.cc/v2/device/thing/status"), move |headers, body| {
            let b: Value = serde_json::from_slice(body).unwrap();
            p.borrow_mut().push((header(headers, "Authorization").unwrap_or_default().to_string(), b));
            answer(200, ok(json!({})))
        });
    }
    posted
}

fn source(email: &str) -> Sonoff {
    testing::open(json!({"app_id": APP_ID, "account": email}), Some(json!({"app_secret": APP_SECRET, "password": "pw"})))
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// The devices of the local network: what each was ordered, read with its key (`None`: an order
/// it could not read).
type Orders = Rc<RefCell<HashMap<String, Vec<(String, Option<Value>)>>>>;

fn lan(devices: Vec<(&'static str, &'static str, &'static str)>) -> Orders {
    let orders: Orders = Rc::default();
    for (ip, id, devicekey) in devices {
        let o = orders.clone();
        testing::respond("POST", &format!("http://{ip}:8081/zeroconf/"), move |_, body| {
            let b: Value = serde_json::from_slice(body).unwrap();
            assert_eq!(b["deviceid"], id);
            let read = local::open(&local::key(devicekey), b["data"].as_str().unwrap(), b["iv"].as_str().unwrap());
            let refused = read.is_none();
            o.borrow_mut().entry(ip.to_string()).or_default().push((b["sequence"].as_str().unwrap().to_string(), read.map(Value::Object)));
            answer(200, json!({"seq": 1, "sequence": b["sequence"], "error": if refused { 400 } else { 0 }}))
        });
    }
    orders
}

/// What a device announces: its state ciphered with `devicekey`, cut in pieces of 249 characters.
fn announce(id: &str, ip: &str, devicekey: &str, seq: i64, state: Value) -> Vec<u8> {
    let iv = [7u8; 16];
    let data = STANDARD.encode(local::encrypt(&local::key(devicekey), &iv, state.to_string().as_bytes()));
    let mut txt: std::collections::BTreeMap<String, String> =
        [("id", id.to_string()), ("type", "plug".into()), ("encrypt", "true".into()), ("iv", STANDARD.encode(iv)), ("seq", seq.to_string())]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
    for (i, piece) in data.as_bytes().chunks(249).enumerate() {
        txt.insert(format!("data{}", i + 1), String::from_utf8(piece.to_vec()).unwrap());
    }
    host::announce_json(&Announced { name: format!("eWeLink_{id}"), ip: ip.parse().unwrap(), port: 8081, txt })
}

fn watched() -> u32 {
    testing::subscribed().iter().position(|u| u == "mdns://_ewelink._tcp").expect("watched") as u32 + 1
}

#[test]
fn the_cipher_is_ewelinks() {
    // Worked out by openssl: AES-128-CBC, key md5 of the devicekey, PKCS#7.
    let iv: [u8; 16] = core::array::from_fn(|i| i as u8);
    assert_eq!(STANDARD.encode(local::encrypt(&local::key(KEY), &iv, br#"{"switch":"on"}"#)), "PDeelgM45CPKQWNXiOLGyQ==");
    assert_eq!(local::open(&local::key(KEY), "PDeelgM45CPKQWNXiOLGyQ==", "AAECAwQFBgcICQoLDA0ODw=="), Some(params(json!({"switch": "on"}))));
    assert_eq!(local::open(&local::key("another"), "PDeelgM45CPKQWNXiOLGyQ==", "AAECAwQFBgcICQoLDA0ODw=="), None);
    // The login's signature: HMAC-SHA256 of the body with the App Secret, in Base64 (the example
    // of eWeLink's documentation).
    assert_eq!(cloud::sign("abc", b"ABC_123"), "v1+mfNY2ukxswM8sZOTg99srZsVnUVv9DGXeav1096M=");
}

#[test]
fn the_cloud_gives_the_devices_and_their_state() {
    cloud(vec![home()]);
    let s = source("home@example.com");
    let d = s.describe().unwrap();
    let refs: Vec<(&str, &str)> = d.devices.iter().map(|x| (x.reference.as_str(), x.kind.as_str())).collect();
    assert_eq!(
        refs,
        vec![
            ("1000000001", "switch.relay"),
            ("1000000002-1", "switch.relay"),
            ("1000000002-2", "switch.relay"),
            ("1000000003", "switch.relay"),
            ("1000000003-sensors", "sensor"),
            ("1000000004", "light"),
            ("1000000005", "sensor"),
            ("1000000006", "switch.relay"),
        ]
    );
    assert_eq!(d.devices[0].traits, vec!["switch.relay@1", "energy.power@1"]);
    let states = testing::check(&s, MANIFEST);
    assert_eq!(states["1000000001"], params(json!({"on": true, "power": 1815.2, "voltage": 231.2, "current": 7.85})));
    assert_eq!(states["1000000002-1"]["on"], json!(true));
    assert_eq!(states["1000000002-2"]["on"], json!(false));
    assert_eq!(states["1000000003-sensors"], params(json!({"temperature": 12.4, "humidity": 71.0})));
    assert_eq!(states["1000000004"], params(json!({"on": true, "brightness": 40})));
    assert_eq!(states["1000000005"], params(json!({"open": false})));
    assert!(!states.contains_key("1000000006"), "offline for eWeLink: unavailable");
    // Not heard on the local network: the orders go through the cloud, with the access.
    let posted = cloud(vec![home()]);
    let s = source("home@example.com");
    s.act("1000000002-2", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    s.act("1000000004", "light", "set", &params(json!({"brightness": 70}))).unwrap();
    s.act("1000000004", "light", "set", &params(json!({"on": false}))).unwrap();
    let posted = posted.borrow();
    assert_eq!(posted[0], ("Bearer at-home@example.com".to_string(), json!({"type": 1, "id": "1000000002", "params": {"switches": [{"switch": "on", "outlet": 1}]}})));
    assert_eq!(posted[1].1["params"], json!({"switch": "on", "brightness": 70, "mode": 0}));
    assert_eq!(posted[2].1["params"], json!({"switch": "off"}));
}

#[test]
fn the_account_is_found_in_its_region_and_its_access_kept() {
    let mut far = home();
    far.region = "us";
    cloud(vec![far]);
    let s = source("home@example.com");
    s.describe().unwrap();
    let logins = testing::requests().iter().filter(|r| r.contains("/v2/user/login")).count();
    assert_eq!(logins, 2, "eu, then the region eWeLink gives");
    assert!(testing::requests().iter().any(|r| r.contains("https://us-apia.coolkit.cc/v2/device/thing")));
    // The access is kept: no login at each reading.
    s.read().unwrap();
    assert_eq!(testing::requests().iter().filter(|r| r.contains("/v2/user/login")).count(), 2);
    // A wrong password, or a wrong App Secret, says so.
    let err = |r: Result<Described>| format!("{:?}", r.err().unwrap());
    cloud(vec![home()]);
    let wrong: Sonoff = testing::open(json!({"app_id": APP_ID, "account": "home@example.com"}), Some(json!({"app_secret": APP_SECRET, "password": "nope"})));
    assert!(err(wrong.describe()).contains("password"));
    let wrong: Sonoff = testing::open(json!({"app_id": APP_ID, "account": "home@example.com"}), Some(json!({"app_secret": "other", "password": "pw"})));
    assert!(err(wrong.describe()).contains("App Secret"));
    assert!(Sonoff::open(json!({"app_id": APP_ID, "account": "a@b.c", "country_code": "33"}), Some(json!({"app_secret": "x", "password": "y"}))).is_err());
    assert!(Sonoff::open(json!({"app_id": APP_ID, "account": "a@b.c", "region": "mars"}), Some(json!({"app_secret": "x", "password": "y"}))).is_err());
}

#[test]
fn a_device_heard_is_read_and_driven_on_the_local_network() {
    let posted = cloud(vec![home()]);
    let orders = lan(vec![(PLUG_IP, "1000000001", KEY), ("192.168.1.61", "1000000002", "key-of-the-t1")]);
    let s = source("home@example.com");
    s.describe().unwrap();
    // Turned off by its own button: it says so, with its power.
    let changed = testing::changed_count();
    s.on_message(watched(), &announce("1000000001", PLUG_IP, KEY, 12, json!({"switch": "off", "power": "0.00"}))).unwrap();
    assert_eq!(testing::changed_count(), changed + 1);
    // The same announce again (the answer to the question of every minute): nothing new.
    s.on_message(watched(), &announce("1000000001", PLUG_IP, KEY, 12, json!({"switch": "off", "power": "0.00"}))).unwrap();
    assert_eq!(testing::changed_count(), changed + 1);
    let states = testing::check(&s, MANIFEST);
    assert_eq!(states["1000000001"]["on"], json!(false));
    assert_eq!(states["1000000001"]["power"], json!(0.0));
    // Ordered directly, ciphered with its key.
    s.act("1000000001", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    s.on_message(watched(), &announce("1000000002", "192.168.1.61", "key-of-the-t1", 3, json!({"switches": [{"switch": "on", "outlet": 0}]}))).unwrap();
    s.act("1000000002-2", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    assert!(posted.borrow().is_empty(), "nothing through the cloud");
    let orders = orders.borrow();
    assert_eq!(orders[PLUG_IP][0].1, Some(json!({"switch": "on"})));
    assert_eq!(orders["192.168.1.61"][0].1, Some(json!({"switches": [{"switch": "on", "outlet": 1}]})));
    assert!(testing::requests().iter().any(|r| r.contains("http://192.168.1.60:8081/zeroconf/switch")));
    assert!(testing::requests().iter().any(|r| r.contains("http://192.168.1.61:8081/zeroconf/switches")));
    let states = testing::check(&s, MANIFEST);
    assert_eq!((states["1000000002-1"]["on"].clone(), states["1000000002-2"]["on"].clone()), (json!(true), json!(true)));
    // Each order a sequence of its own, growing.
    let a: i64 = orders[PLUG_IP][0].0.parse().unwrap();
    let b: i64 = orders["192.168.1.61"][0].0.parse().unwrap();
    assert!(b > a);
}

#[test]
fn a_device_that_does_not_answer_is_driven_through_the_cloud() {
    let posted = cloud(vec![home()]);
    let s = source("home@example.com");
    s.describe().unwrap();
    // Heard, but nothing answers at its address.
    s.on_message(watched(), &announce("1000000001", PLUG_IP, KEY, 1, json!({"switch": "on"}))).unwrap();
    s.act("1000000001", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(posted.borrow().len(), 1);
    // Heard with another key (the device paired again since): its announces are not read, its
    // orders go through the cloud.
    let posted = cloud(vec![home()]);
    let orders = lan(vec![(PLUG_IP, "1000000001", "the-new-key")]);
    let s = source("home@example.com");
    s.describe().unwrap();
    s.on_message(watched(), &announce("1000000001", PLUG_IP, "the-new-key", 2, json!({"switch": "off"}))).unwrap();
    assert_eq!(testing::check(&s, MANIFEST)["1000000001"]["on"], json!(true), "the cloud's word");
    s.act("1000000001", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(posted.borrow().len(), 1, "refused by the device, through the cloud");
    assert_eq!(orders.borrow()[PLUG_IP][0].1, None, "tried first, unreadable for it");
}

#[test]
fn without_the_cloud_the_devices_heard_still_answer() {
    cloud(vec![home()]);
    lan(vec![(PLUG_IP, "1000000001", KEY)]);
    let s = source("home@example.com");
    s.describe().unwrap();
    s.on_message(watched(), &announce("1000000001", PLUG_IP, KEY, 5, json!({"switch": "off", "power": "0"}))).unwrap();
    testing::check(&s, MANIFEST);
    // The cloud goes down.
    testing::respond("GET", "https://eu-apia.coolkit.cc/v2/device/thing", |_, _| answer(503, json!({})));
    testing::set_now(host::now() + CLOUD_EVERY_S + 1);
    s.on_message(watched(), &announce("1000000001", PLUG_IP, KEY, 6, json!({"switch": "on"}))).unwrap();
    let states = testing::check(&s, MANIFEST);
    assert_eq!(states["1000000001"]["on"], json!(true));
    assert!(!states.contains_key("1000000002-1"), "not heard, unknown without the cloud: unavailable");
    s.act("1000000001", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
}

#[test]
fn a_device_of_another_installation_heard_is_left_alone() {
    // Two homes on the same network: each source knows its own devices only.
    let mut other = home();
    other.email = "other@example.com";
    other.devices.retain(|d| d["deviceid"] == "1000000006");
    cloud(vec![home(), other]);
    let orders = lan(vec![(PLUG_IP, "1000000001", KEY)]);
    let theirs = source("other@example.com");
    theirs.describe().unwrap();
    theirs.on_message(watched(), &announce("1000000001", PLUG_IP, KEY, 9, json!({"switch": "on"}))).unwrap();
    let states = testing::check(&theirs, MANIFEST);
    assert!(!states.contains_key("1000000001"));
    assert!(theirs.act("1000000001", "switch.relay", "set", &params(json!({"on": false}))).is_err());
    assert!(orders.borrow().is_empty(), "never ordered another's device");
    let diag = theirs.diagnostic().unwrap();
    assert!(diag["devices"].as_array().unwrap().iter().all(|d| d["local"].is_null()));
    // Nor the keys of its own in its diagnostic.
    let mine = source("home@example.com");
    let diag = mine.diagnostic().unwrap().to_string();
    assert!(!diag.contains(KEY) && !diag.contains(APP_SECRET) && !diag.contains("at-home"));
}
