use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const KEY: &str = "abcdefghijklmnop";

/// A robot on a TCP stream: answers the hello of its protocol, then the commands.
struct Fake {
    version: [u8; 3],
    key: &'static str,
    connect: Option<u32>,
    ack: u32,
    status: Value,
    got: Vec<(String, Value)>,
}

fn robot(version: [u8; 3], status: Value) -> Rc<RefCell<Fake>> {
    let fake = Rc::new(RefCell::new(Fake { version, key: KEY, connect: None, ack: 4242, status, got: vec![] }));
    let f = fake.clone();
    testing::answer_sent(move |_sub, data| {
        let mut f = f.borrow_mut();
        let mut buf = data.to_vec();
        let keys = Keys { local_key: f.key, connect_nonce: f.connect.unwrap_or(0), ack_nonce: f.connect.map(|_| f.ack) };
        let Some(Some(m)) = frame::next(&mut buf, &keys) else { return vec![] };
        if m.version != f.version {
            return vec![];
        }
        let reply = |f: &Fake, protocol: u16, payload: Option<Vec<u8>>| {
            let keys = Keys { local_key: f.key, connect_nonce: f.connect.unwrap_or(0), ack_nonce: Some(f.ack) };
            frame::build(&Msg { version: f.version, seq: m.seq, random: if payload.is_none() { f.ack } else { 777 }, timestamp: 1_700_000_100, protocol, payload }, &keys)
        };
        if m.protocol == frame::HELLO_REQUEST {
            f.connect = Some(m.random);
            return vec![reply(&f, frame::HELLO_RESPONSE, None)];
        }
        let v: Value = serde_json::from_slice(m.payload.as_deref().unwrap_or_default()).unwrap();
        let inner: Value = serde_json::from_str(v["dps"]["101"].as_str().unwrap()).unwrap();
        let method = inner["method"].as_str().unwrap().to_string();
        f.got.push((method.clone(), inner["params"].clone()));
        let result = if method == "get_status" { json!([f.status.clone()]) } else { json!(["ok"]) };
        let answer = json!({"dps": {"102": json!({"id": inner["id"], "result": result}).to_string()}, "t": 1}).to_string();
        // A push of the robot first, which is not the answer.
        let push = json!({"dps": {"121": 5}, "t": 1}).to_string();
        vec![reply(&f, 102, Some(push.into_bytes())), reply(&f, 102, Some(answer.into_bytes()))]
    });
    fake
}

fn status() -> Value {
    json!({"state": 8, "battery": 87, "fan_power": 102, "error_code": 0, "clean_area": 32_500_000, "clean_time": 2400})
}

fn account() {
    testing::account(
        "roborock",
        &json!({"email": "a@b.fr", "devices": {
            "duid1": {"name": "Aspirateur", "key": KEY, "model": "roborock.vacuum.a15"},
            "duid2": {"name": "Étage", "key": "qrstuvwxyz012345", "model": "roborock.vacuum.a75"}
        }}),
    );
}

/// The source, its robot heard on the network.
fn source(version: [u8; 3]) -> (Roborock, Rc<RefCell<Fake>>) {
    testing::reset();
    account();
    let fake = robot(version, status());
    let b: Roborock = testing::open(json!({}), None);
    b.describe().unwrap();
    hear(&b, "duid1", "192.168.1.40");
    (b, fake)
}

fn hear(b: &Roborock, duid: &str, ip: &str) {
    let mut data = vec![192, 168, 1, 40];
    data.extend(frame::make_announce(frame::V1, duid, ip));
    b.on_message(b.listening.get().expect("listening"), &data).unwrap();
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn a_robot_heard_is_read_and_driven() {
    for version in [frame::V1, frame::L01] {
        let (b, fake) = source(version);
        let s = testing::check(&b, MANIFEST);
        assert_eq!(s["duid1"]["status"], "docked");
        assert_eq!(s["duid1"]["battery"], 87);
        assert_eq!(s["duid1"]["fan_speed"], "balanced");
        assert_eq!(s["duid1"]["fan_speeds"], json!(["quiet", "balanced", "turbo", "max", "gentle", "auto", "max_plus"]));
        assert_eq!((s["duid1"]["area"].clone(), s["duid1"]["duration"].clone()), (json!(32.5), json!(40)));
        assert!(!s.contains_key("duid2"), "not heard: not read");
        assert!(testing::subscribed().iter().any(|u| u == "tcp://192.168.1.40:58867"));
        b.act("duid1", TRAIT, "start", &Map::new()).unwrap();
        b.act("duid1", TRAIT, "dock", &Map::new()).unwrap();
        b.act("duid1", TRAIT, "set", &params(json!({"fan_speed": "turbo"}))).unwrap();
        let got: Vec<(String, Value)> = fake.borrow().got.iter().filter(|(m, _)| m != "get_status").cloned().collect();
        assert_eq!(got, vec![("app_start".into(), json!([])), ("app_charge".into(), json!([])), ("set_custom_mode".into(), json!([103]))]);
        assert!(b.act("duid1", TRAIT, "set", &params(json!({"fan_speed": "loud"}))).is_err());
    }
}

#[test]
fn only_the_robots_of_this_account() {
    let (b, fake) = source(frame::V1);
    // A robot of another home announces itself: neither kept nor reached.
    hear(&b, "someone-else", "192.168.1.99");
    b.read().unwrap();
    assert!(!testing::subscribed().iter().any(|u| u.contains("192.168.1.99")));
    assert_eq!(host::store_get("ip:someone-else"), None);
    assert!(matches!(b.act("someone-else", TRAIT, "start", &Map::new()), Err(Error::Invalid(_))));
    assert!(fake.borrow().got.iter().all(|(m, _)| m != "app_start"));
    let diag = b.diagnostic().unwrap();
    assert_eq!((diag["robots"].clone(), diag["heard"].clone()), (json!(2), json!(1)));
    assert!(!diag.to_string().contains(KEY), "no key in the diagnostic");
}

#[test]
fn a_wrong_key_reads_nothing() {
    testing::reset();
    account();
    let fake = robot(frame::V1, status());
    fake.borrow_mut().key = "0000000000000000";
    let b: Roborock = testing::open(json!({}), None);
    b.describe().unwrap();
    hear(&b, "duid1", "192.168.1.40");
    assert!(b.read().unwrap().is_empty());
    assert!(b.act("duid1", TRAIT, "start", &Map::new()).is_err());
}

#[test]
fn states_and_commands() {
    assert_eq!(status_of(5), "cleaning");
    assert_eq!(status_of(18), "cleaning");
    assert_eq!(status_of(6), "returning");
    assert_eq!(status_of(100), "docked");
    assert_eq!(status_of(10), "paused");
    assert_eq!(status_of(12), "error");
    assert_eq!(status_of(3), "idle");
    let s = state_of(&json!({"state": 12, "error_code": 8, "fan_power": 77}));
    assert_eq!((s["error"].clone(), s["fan_speed"].clone()), (json!("trapped"), json!("medium")));
    assert_eq!(state_of(&json!({"state": 12, "error_code": 99}))["error"], "other");
    // An older robot: its own table.
    assert_eq!(command_of("set", &params(json!({"fan_speed": "turbo"})), Some(60)).unwrap(), ("set_custom_mode", json!([90])));
    assert_eq!(command_of("locate", &Map::new(), None).unwrap().0, "find_me");
    assert!(command_of("fly", &Map::new(), None).is_err());
}

#[test]
fn hawk_signature() {
    let rriot = json!({"u": "user1", "s": "sess1", "h": "hkey1"});
    // Computed with Python's hmac, as the Roborock app signs.
    assert_eq!(
        hawk(&rriot, "/v3/user/homes/42", 1_700_000_000, "abc").unwrap(),
        "Hawk id=\"user1\",s=\"sess1\",ts=\"1700000000\",nonce=\"abc\",mac=\"FUBVntaCYv7nEqAOxdStDryrZLGcWTwdhgJvEvmZTns=\""
    );
}

fn cloud() {
    testing::answer_json(
        "POST",
        "euiot.roborock.com/api/v1/getUrlByEmail",
        &json!({"code": 200, "data": {"url": "https://euiot.roborock.com", "country": "FR", "countrycode": "33"}}),
    );
    testing::answer_json("POST", "/api/v4/email/code/send", &json!({"code": 200, "data": null}));
    testing::answer_json("POST", "/api/v3/key/sign", &json!({"code": 200, "data": {"k": "signed"}}));
    testing::answer_json("GET", "/api/v3/app/agreement/latest", &json!({"code": 200, "data": {"majorVersion": 15, "minorVersion": 2}}));
    testing::respond("POST", "/api/v4/auth/email/login/code", |headers, body| {
        assert!(headers.contains(&("x-mercy-k", "signed")));
        let f = String::from_utf8_lossy(body);
        assert!(f.contains("email=a%40b.fr") && f.contains("code=123456") && f.contains("majorVersion=15") && f.contains("countryCode=33"), "{f}");
        Answer {
            status: 200,
            headers: vec![],
            body: json!({"code": 200, "data": {"token": "tok", "rriot": {"u": "u", "s": "s", "h": "h", "k": "k", "r": {"a": "https://api-eu.roborock.com"}}}})
                .to_string()
                .into_bytes(),
        }
    });
    testing::answer_json("GET", "/api/v1/getHomeDetail", &json!({"code": 200, "data": {"rrHomeId": 42}}));
    testing::respond("GET", "api-eu.roborock.com/v3/user/homes/42", |headers, _| {
        assert!(headers.iter().any(|(k, v)| *k == "Authorization" && v.starts_with("Hawk id=\"u\",s=\"s\"")));
        let home = json!({"success": true, "result": {
            "products": [{"id": "p1", "model": "roborock.vacuum.a15", "category": "robot.vacuum.cleaner"}, {"id": "p2", "model": "roborock.wetdryvac.a56", "category": "roborock.wetdryvac"}],
            "devices": [{"duid": "duid1", "name": "Aspirateur", "localKey": KEY, "productId": "p1", "pv": "1.0"}, {"duid": "w1", "name": "Dyad", "localKey": "zzzzzzzzzzzzzzzz", "productId": "p2", "pv": "A01"}],
            "receivedDevices": [{"duid": "duid9", "name": "Partagé", "localKey": "0123456789abcdef", "productId": "p1", "pv": "1.0"}]
        }});
        Answer { status: 200, headers: vec![], body: home.to_string().into_bytes() }
    });
}

#[test]
fn the_account_gives_the_robots_with_the_code_it_emails() {
    testing::reset();
    cloud();
    testing::account("roborock", &json!({"email": "a@b.fr"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("« Code »")));
    assert!(testing::requests().iter().any(|r| r.ends_with("/api/v4/email/code/send")));
    testing::account("roborock", &json!({"email": "a@b.fr", "code": "123456"}));
    Account::check().unwrap();
    let a = host::account("roborock").unwrap();
    assert_eq!(a["code"], Value::Null);
    assert_eq!(a["devices"]["duid1"]["key"], KEY);
    assert_eq!(a["devices"]["duid9"]["name"], "Partagé", "shared with this account");
    assert!(a["devices"].get("w1").is_none());
    assert_eq!(a["shown"], json!({"devices": ["Aspirateur", "Partagé"], "not_handled": ["Dyad"]}));
    // Checked again: the token kept, no code asked.
    let logins = || testing::requests().iter().filter(|r| r.contains("/login/code")).count();
    Account::check().unwrap();
    assert_eq!(logins(), 1);
    // A token no longer taken: a new code is sent.
    testing::answer_json("GET", "/api/v1/getHomeDetail", &json!({"code": 2010, "msg": "invalid token"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("expiré")));
}

#[test]
fn what_the_account_refuses_says_so() {
    testing::reset();
    cloud();
    testing::respond("POST", "/api/v4/auth/email/login/code", |_, _| Answer { status: 200, headers: vec![], body: br#"{"code":2018,"msg":"invalid code"}"#.to_vec() });
    testing::account("roborock", &json!({"email": "a@b.fr", "code": "000000"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("refusé")));
    testing::reset();
    for base in BASE_URLS {
        testing::answer_json("POST", &format!("{base}/api/v1/getUrlByEmail"), &json!({"code": 2008, "msg": "account does not exist"}));
    }
    testing::account("roborock", &json!({"email": "nobody@b.fr"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("aucun compte")));
}
