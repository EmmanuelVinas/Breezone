use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;

fn ok(body: Value) -> Answer {
    Answer { status: 200, headers: vec![], body: json!({"statusCode": 100, "message": "success", "body": body}).to_string().into_bytes() }
}

fn params(v: Value) -> State {
    breezone_module_sdk::serde_json::from_value(v).unwrap()
}

fn state<'a>(read: &'a [(String, State)], reference: &str) -> &'a State {
    &read.iter().find(|(r, _)| r == reference).unwrap_or_else(|| panic!("{reference} in {read:?}")).1
}

/// An account and its devices: each call must be signed with its token and secret.
fn cloud(token: &'static str, secret: &'static str) {
    testing::account("switchbot", &json!({"token": token, "secret": secret}));
    let signed = move |headers: &[(&str, &str)]| {
        let h = |k: &str| headers.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()).unwrap_or_default();
        h("Authorization") == token && h("sign") == sign(token, secret, h("t").parse().unwrap(), &h("nonce"))
    };
    testing::respond("GET", "/v1.1/devices", move |headers, _| {
        if !signed(headers) {
            return Answer { status: 401, headers: vec![], body: br#"{"message":"Unauthorized"}"#.to_vec() };
        }
        ok(json!({"deviceList": [
            {"deviceId": "PLUG1", "deviceName": "Prise bureau", "deviceType": "Plug Mini (EU)", "enableCloudService": true, "hubDeviceId": ""},
            {"deviceId": "CURT1", "deviceName": "Rideau salon", "deviceType": "Curtain3", "enableCloudService": true, "hubDeviceId": "HUB"},
            {"deviceId": "METER1", "deviceName": "Thermomètre", "deviceType": "MeterPlus", "enableCloudService": true, "hubDeviceId": "HUB"},
            {"deviceId": "LOCK1", "deviceName": "Porte d'entrée", "deviceType": "Smart Lock Pro", "enableCloudService": true, "hubDeviceId": "HUB"},
            {"deviceId": "BULB1", "deviceName": "Lampe", "deviceType": "Color Bulb", "enableCloudService": true, "hubDeviceId": ""},
            {"deviceId": "BOT2", "deviceName": "Bot cafetière", "deviceType": "Bot", "enableCloudService": false, "hubDeviceId": "HUB"},
            {"deviceId": "HUB", "deviceName": "Hub", "deviceType": "Hub Mini", "hubDeviceId": ""},
            {"deviceId": "VAC", "deviceName": "Aspirateur", "deviceType": "K10+", "hubDeviceId": ""}
        ]}))
    });
    for (id, status) in [
        ("PLUG1", json!({"power": "on", "voltage": 231.2, "weight": 42.34, "electricCurrent": 0.2})),
        ("CURT1", json!({"slidePosition": 30, "moving": false, "battery": 80})),
        ("METER1", json!({"temperature": 21.4, "humidity": 48, "battery": 100})),
        ("LOCK1", json!({"lockState": "unlocked", "doorState": "closed", "battery": 90})),
        ("BULB1", json!({"power": "on", "brightness": 60, "color": "255:128:0", "colorTemperature": 0})),
    ] {
        testing::respond("GET", &format!("/devices/{id}/status"), move |headers, _| {
            if !signed(headers) {
                return Answer { status: 401, headers: vec![], body: br#"{"message":"Unauthorized"}"#.to_vec() };
            }
            ok(status.clone())
        });
    }
}

#[test]
fn a_call_is_signed_as_the_app_signs() {
    // base64(HMAC-SHA256("secret", "tok1700000000000abc")), from Python's hmac.
    assert_eq!(sign("tok", "secret", 1_700_000_000_000, "abc"), "l6OyEmQ0/K6xslB/nBMp/sbA9wMTpmjoViAxHeKbM0g=");
}

#[test]
fn the_account_lists_its_devices_and_says_what_it_does_not_handle() {
    testing::reset();
    cloud("tok", "sec");
    Account::check().unwrap();
    let kept = host::account("switchbot").unwrap();
    assert_eq!(kept["shown"]["devices"], json!(["Prise bureau", "Rideau salon", "Thermomètre", "Porte d'entrée", "Lampe"]));
    let others = kept["shown"]["not_handled"].to_string();
    assert!(others.contains("Bot cafetière (service cloud") && others.contains("Aspirateur (K10+)") && !others.contains("Hub"), "{others}");

    testing::reset();
    cloud("tok", "sec");
    testing::account("switchbot", &json!({"token": "tok", "secret": "wrong"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("clé secrète")));
}

#[test]
fn the_devices_and_their_state() {
    testing::reset();
    cloud("tok", "sec");
    let s = SwitchBot::open(json!({}), None).unwrap();
    let d = s.describe().unwrap();
    let traits: Vec<(String, Vec<String>)> = d.devices.iter().map(|d| (d.reference.clone(), d.traits.clone())).collect();
    assert_eq!(traits[0], ("PLUG1".to_string(), vec!["switch.relay@1".to_string(), "energy.power@1".to_string()]));
    assert_eq!(d.devices.len(), 5, "the hub, a device without its cloud service and an unknown one are not devices");
    let r = s.read().unwrap();
    assert_eq!((state(&r, "PLUG1")["on"].clone(), state(&r, "PLUG1")["power"].clone()), (json!(true), json!(42.3)));
    assert_eq!(state(&r, "CURT1")["position"], json!(70), "SwitchBot says 30 closed: 70 % open");
    assert_eq!((state(&r, "METER1")["temperature"].clone(), state(&r, "METER1")["humidity"].clone()), (json!(21.4), json!(48.0)));
    assert_eq!((state(&r, "LOCK1")["locked"].clone(), state(&r, "LOCK1")["status"].clone()), (json!(false), json!("unlocked")));
    let bulb = state(&r, "BULB1");
    assert_eq!((bulb["brightness"].clone(), bulb["color"].clone()), (json!(60), json!("#ff8000")));
    assert!(bulb.get("color_temp").is_none(), "a white of 0: in colour");

    // Read again at once: nothing asked, within the 10 000 calls of a day.
    let before = testing::requests().len();
    s.read().unwrap();
    assert_eq!(testing::requests().len(), before);
}

#[test]
fn the_calls_of_a_day_set_how_often_a_device_is_read() {
    assert_eq!(SwitchBot::every_s(1), 60);
    assert_eq!(SwitchBot::every_s(5), 60);
    assert_eq!(SwitchBot::every_s(20), 216, "20 devices: 8000 reads a day");
}

#[test]
fn the_orders_given() {
    testing::reset();
    cloud("tok", "sec");
    testing::respond("POST", "/commands", |_, _| ok(json!({})));
    let s = SwitchBot::open(json!({}), None).unwrap();
    s.describe().unwrap();
    s.act("PLUG1", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    s.act("CURT1", "cover.position", "set", &params(json!({"position": 100}))).unwrap();
    s.act("CURT1", "cover.position", "stop", &State::new()).unwrap();
    s.act("LOCK1", "lock", "set", &params(json!({"locked": true}))).unwrap();
    s.act("BULB1", "light", "set", &params(json!({"on": true, "brightness": 30, "color": "#00ff10"}))).unwrap();
    s.act("BULB1", "light", "set", &params(json!({"color_temp": 9000}))).unwrap();
    assert!(s.act("METER1", "light", "set", &params(json!({"on": true}))).is_err());
    assert!(s.act("OTHER", "switch.relay", "set", &params(json!({"on": true}))).is_err(), "a device of another account is not driven");
    let posts: Vec<String> = testing::requests().into_iter().filter(|r| r.starts_with("POST")).collect();
    assert_eq!(posts.len(), 8, "{posts:?}");
    assert!(posts[0].contains("/devices/PLUG1/commands"));
}

#[test]
fn the_commands_of_each_device() {
    let c = |k, t, a, p| command_of(k, t, a, &params(p)).unwrap();
    assert_eq!(c(Kind::Curtain, "cover.position", "set", json!({"position": 100})), vec![("setPosition".to_string(), json!("0,ff,0"))]);
    assert_eq!(c(Kind::RollerShade, "cover.position", "set", json!({"position": 25})), vec![("setPosition".to_string(), json!(75))]);
    assert_eq!(c(Kind::Light, "light", "set", json!({"color": "#00ff10"})), vec![("setColor".to_string(), json!("0:255:16"))]);
    assert_eq!(c(Kind::Light, "light", "set", json!({"on": false, "brightness": 50})), vec![("turnOff".to_string(), json!("default"))]);
    assert_eq!(c(Kind::Light, "light", "set", json!({"color_temp": 9000})), vec![("setColorTemperature".to_string(), json!(6500))]);
    assert_eq!(c(Kind::Lock, "lock", "set", json!({"locked": false})), vec![("unlock".to_string(), json!("default"))]);
    assert!(command_of(Kind::RollerShade, "cover.position", "stop", &State::new()).is_err());
}

#[test]
fn a_device_offline_does_not_hide_the_others() {
    testing::reset();
    cloud("tok", "sec");
    testing::respond("GET", "/devices/CURT1/status", |_, _| Answer { status: 200, headers: vec![], body: br#"{"statusCode":171,"message":"hub offline","body":{}}"#.to_vec() });
    let s = SwitchBot::open(json!({}), None).unwrap();
    let r = s.read().unwrap();
    assert!(r.iter().all(|(id, _)| id != "CURT1"));
    assert_eq!(state(&r, "PLUG1")["on"], json!(true));
}

/// Two homes (two installations), each with its SwitchBot account: each source signs with its own
/// token and secret, lists only its devices, and no token nor secret shows in the diagnostic.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    cloud("tok", "sec");
    let mine = SwitchBot::open(json!({}), None).unwrap();
    mine.read().unwrap();

    testing::reset();
    testing::account("switchbot", &json!({"token": "other", "secret": "theirs"}));
    testing::respond("GET", "/v1.1/devices", |headers, _| {
        let h = |k: &str| headers.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()).unwrap_or_default();
        assert_eq!(h("Authorization"), "other");
        assert_eq!(h("sign"), sign("other", "theirs", h("t").parse().unwrap(), &h("nonce")), "signed with its own secret");
        ok(json!({"deviceList": [{"deviceId": "PLUG9", "deviceName": "Prise garage", "deviceType": "Plug", "enableCloudService": true}]}))
    });
    testing::respond("GET", "/devices/PLUG9/status", |_, _| ok(json!({"power": "off"})));
    let theirs = SwitchBot::open(json!({}), None).unwrap();
    let r = theirs.read().unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].0, "PLUG9");
    assert!(theirs.act("PLUG1", "switch.relay", "set", &params(json!({"on": true}))).is_err());
    let diag = theirs.diagnostic().unwrap().to_string() + &mine.diagnostic().unwrap().to_string();
    assert!(!diag.contains("tok") && !diag.contains("sec") && !diag.contains("other") && !diag.contains("theirs"), "{diag}");
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = breezone_module_sdk::serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["roles"], json!(["account", "driver"]));
}
