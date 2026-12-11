use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;

const MANIFEST: &str = include_str!("../manifest.json");
const TOKEN: &str = "eyJraWQiOiJ0ZXN0In0.eyJleHAiOjE4MDAwMDAwMDB9.c2lnbmF0dXJl";

fn info(serial: &str, software: &str) -> String {
    format!("<?xml version='1.0' encoding='UTF-8'?>\n<envoy_info>\n  <time>1695769628</time>\n  <device>\n    <sn>{serial}</sn>\n    <software>{software}</software>\n    <imeter>true</imeter>\n  </device>\n  <web-tokens>true</web-tokens>\n</envoy_info>")
}

/// An IQ Gateway Metered on firmware 7.6, with CTs, five micro-inverters and one IQ Battery 3T
/// (values shaped after the fixtures of pyenphase).
fn metered(base: &str, serial: &str) {
    testing::answer("GET", &format!("{base}/info"), 200, info(serial, "D7.6.185"));
    testing::answer_json(
        "GET",
        &format!("{base}/production.json"),
        &json!({
            "production": [
                {"type": "inverters", "activeCount": 5, "wNow": 1510, "whLifetime": 45349},
                {"type": "eim", "measurementType": "production", "activeCount": 1, "wNow": 1523.4, "whToday": 8456.2, "whLifetime": 2432969.956}
            ],
            "consumption": [
                {"type": "eim", "measurementType": "total-consumption", "activeCount": 1, "wNow": 2047.0, "whToday": 63.155},
                {"type": "eim", "measurementType": "net-consumption", "activeCount": 1, "wNow": 524.536, "whToday": 0}
            ],
            "storage": [{"type": "acb", "activeCount": 0, "wNow": 0, "whNow": 0, "state": "idle"}]
        }),
    );
    let inverters: Vec<Value> =
        (0..5).map(|i| json!({"serialNumber": format!("48224303311{i}"), "lastReportDate": 1695752919, "devType": 1, "lastReportWatts": 300 + i, "maxReportWatts": 361})).collect();
    testing::answer_json("GET", &format!("{base}/api/v1/production/inverters"), &json!(inverters));
    testing::answer_json(
        "GET",
        &format!("{base}/ivp/meters"),
        &json!([
            {"eid": 704643328, "state": "enabled", "measurementType": "production"},
            {"eid": 704643584, "state": "enabled", "measurementType": "net-consumption"}
        ]),
    );
    testing::answer_json(
        "GET",
        &format!("{base}/ivp/meters/readings"),
        &json!([
            {"eid": 704643328, "activePower": 1523.4, "actEnergyDlvd": 2432969.956, "actEnergyRcvd": 1795.013, "voltage": 238.524},
            {"eid": 704643584, "activePower": 522.043, "actEnergyDlvd": 2404339.266, "actEnergyRcvd": 1125590.088, "voltage": 238.282}
        ]),
    );
    testing::answer_json(
        "GET",
        &format!("{base}/ivp/ensemble/inventory"),
        &json!([{"type": "ENCHARGE", "devices": [{"serial_num": "122249097612", "percentFull": 64, "encharge_capacity": 3500, "operating": true}]}]),
    );
    testing::answer_json("GET", &format!("{base}/ivp/ensemble/power"), &json!({"devices:": [{"serial_num": "122249097612", "real_power_mw": -1250000, "soc": 64}]}));
    testing::answer_json(
        "GET",
        &format!("{base}/admin/lib/tariff"),
        &json!({"tariff": {"currency": {"code": "EUR"}, "storage_settings": {"mode": "self-consumption", "reserved_soc": 15.0, "very_low_soc": 5, "charge_from_grid": true}}, "schedule": {}}),
    );
}

/// The Enlighten account: a session, then a token for the gateway.
fn enlighten() {
    testing::answer_json("POST", LOGIN_URL, &json!({"message": "success", "session_id": "abc123", "is_consumer": true}));
    testing::answer("POST", TOKEN_URL, 200, TOKEN);
}

fn source(host_: &str) -> Enphase {
    testing::open(json!({"host": host_, "email": "me@example.com"}), Some(json!({"password": "secret pass&word"})))
}

fn states(e: &Enphase) -> HashMap<String, State> {
    e.read().unwrap().into_iter().collect()
}

#[test]
fn reads_the_info_of_the_gateway() {
    let i = parse_info(&info("122238082690", "D7.6.185"), "https://x".into()).unwrap();
    assert_eq!((i.serial.as_str(), i.firmware.as_deref(), i.needs_token), ("122238082690", Some("D7.6.185"), true));
    let old = parse_info("<envoy_info><device><sn>1</sn><software>R4.10.35</software></device></envoy_info>", "http://x".into()).unwrap();
    assert!(!old.needs_token, "firmware 4: no token");
    assert_eq!(parse_info("<html>router</html>", "http://x".into()), None);
    assert_eq!(form_encode("a b&c@d"), "a+b%26c%40d");
}

#[test]
fn production_grid_consumption_and_battery() {
    testing::reset();
    metered("https://192.168.1.50", "122238082690");
    enlighten();
    let e = source("192.168.1.50");
    let s = testing::check(&e, MANIFEST);
    let d = e.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("122238082690"));
    assert_eq!(d.firmware.as_deref(), Some("D7.6.185"));
    let refs: Vec<&str> = d.devices.iter().map(|d| d.reference.as_str()).collect();
    assert_eq!(refs.len(), 1 + 5 + 4, "{refs:?}");
    assert!(refs.contains(&"grid") && refs.contains(&"consumption") && refs.contains(&"battery") && refs.contains(&"battery/reserve"));

    let p = &s["production"];
    assert_eq!((p["power"].clone(), p["energy_today"].clone(), p["energy_total"].clone(), p["panels"].clone()), (json!(1523.4), json!(8.456), json!(2432.97), json!(5)));
    assert_eq!(s["inv:482243033114"]["power"], 304.0);
    let g = &s["grid"];
    assert_eq!((g["power"].clone(), g["energy_in"].clone(), g["energy_out"].clone()), (json!(522.0), json!(2404.339), json!(1125.59)));
    assert_eq!(s["consumption"]["power"], 2047.0);
    let b = &s["battery"];
    // The gateway says -1250 W (charging); Breezone counts a charge positive.
    assert_eq!((b["soc"].clone(), b["status"].clone(), b["power"].clone(), b["capacity"].clone()), (json!(64), json!("charging"), json!(1250.0), json!(3.5)));
    assert_eq!(s["battery/reserve"]["value"], 15.0);
    // The token was asked once and is kept; every call to the gateway carries it.
    let req = testing::requests();
    assert_eq!(req.iter().filter(|r| r.contains("entrez")).count(), 1);
    assert_eq!(host::store_get("token:122238082690").as_deref(), Some(TOKEN.as_bytes()));
}

#[test]
fn the_token_goes_with_every_request() {
    testing::reset();
    metered("https://192.168.1.50", "122238082690");
    host::store_set("token:122238082690", Some(TOKEN.as_bytes()));
    let seen = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    let s2 = seen.clone();
    testing::respond("GET", "/production.json", move |headers, _| {
        s2.borrow_mut().push(headers.iter().find(|(k, _)| *k == "Authorization").map(|(_, v)| v.to_string()));
        host::Answer { status: 200, headers: vec![], body: json!({"production": [{"type": "inverters", "activeCount": 1, "wNow": 10, "whLifetime": 1}]}).to_string().into_bytes() }
    });
    let e = source("192.168.1.50");
    e.read().unwrap();
    assert_eq!(seen.borrow().as_slice(), &[Some(format!("Bearer {TOKEN}"))]);
    assert!(!testing::requests().iter().any(|r| r.contains("enlighten")), "the kept token is enough");
}

#[test]
fn a_refused_token_is_asked_again_once() {
    testing::reset();
    metered("https://192.168.1.50", "122238082690");
    host::store_set("token:122238082690", Some("old.token.value".as_bytes()));
    enlighten();
    testing::respond("GET", "/production.json", |headers, _| {
        let ok = headers.iter().any(|(k, v)| *k == "Authorization" && v.ends_with(TOKEN));
        let body = if ok { json!({"production": [{"type": "inverters", "activeCount": 1, "wNow": 10, "whLifetime": 1}]}).to_string() } else { String::new() };
        host::Answer { status: if ok { 200 } else { 401 }, headers: vec![], body: body.into_bytes() }
    });
    let e = source("192.168.1.50");
    assert_eq!(states(&e)["production"]["power"], 10.0);
    assert_eq!(host::store_get("token:122238082690").as_deref(), Some(TOKEN.as_bytes()));
}

#[test]
fn a_pasted_token_needs_no_account() {
    testing::reset();
    metered("https://192.168.1.50", "122238082690");
    let e: Enphase = testing::open(json!({"host": "192.168.1.50"}), Some(json!({"token": TOKEN})));
    assert_eq!(states(&e)["production"]["power"], 1523.4);
    assert!(!testing::requests().iter().any(|r| r.contains("enphaseenergy.com")));
    let none: Enphase = testing::open(json!({"host": "192.168.1.50"}), None);
    *none.info.borrow_mut() = None;
    testing::reset();
    metered("https://192.168.1.50", "122238082690");
    assert!(none.read().unwrap_err().to_string().contains("Enlighten"), "no token, no account: said");
}

#[test]
fn an_old_gateway_answers_in_http_without_a_token() {
    testing::reset();
    testing::answer("GET", "https://192.168.1.51/info", 404, "");
    testing::answer("GET", "http://192.168.1.51/info", 200, "<envoy_info><device><sn>121547060495</sn><software>R4.10.35</software></device></envoy_info>");
    testing::answer_json(
        "GET",
        "http://192.168.1.51/production.json",
        &json!({"production": [{"type": "inverters", "activeCount": 2, "wNow": 410, "whLifetime": 3200000}, {"type": "eim", "measurementType": "production", "activeCount": 0, "wNow": 0}], "storage": [{"type": "acb", "activeCount": 1, "wNow": 300, "percentFull": 80, "state": "discharging"}]}),
    );
    testing::answer_json("GET", "http://192.168.1.51/api/v1/production", &json!({"wattHoursToday": 2100, "wattHoursLifetime": 3200000, "wattsNow": 410}));
    testing::answer("GET", "http://192.168.1.51/api/v1/production/inverters", 401, "");
    testing::answer("GET", "http://192.168.1.51/ivp", 404, "");
    testing::answer("GET", "http://192.168.1.51/admin", 404, "");
    let e: Enphase = testing::open(json!({"host": "192.168.1.51"}), None);
    let s = testing::check(&e, MANIFEST);
    assert_eq!((s["production"]["power"].clone(), s["production"]["energy_today"].clone()), (json!(410.0), json!(2.1)), "the micro-inverters when no CT measures");
    let b = &s["battery"];
    assert_eq!((b["soc"].clone(), b["status"].clone(), b["power"].clone(), b["output_power"].clone()), (json!(80), json!("discharging"), json!(-300.0), json!(300.0)));
    assert!(!s.contains_key("grid") && !s.contains_key("battery/reserve"));
    assert!(testing::requests().iter().all(|r| !r.contains("enphaseenergy.com")));
}

#[test]
fn sets_the_backup_reserve() {
    testing::reset();
    metered("https://192.168.1.50", "122238082690");
    enlighten();
    let put = std::rc::Rc::new(std::cell::RefCell::new(None));
    let p2 = put.clone();
    testing::respond("PUT", "/admin/lib/tariff", move |_, body| {
        *p2.borrow_mut() = Some(serde_json(body));
        host::Answer { status: 200, headers: vec![], body: b"{}".to_vec() }
    });
    let e = source("192.168.1.50");
    e.act("battery/reserve", "generic.number", "set", &State::from_iter([("value".to_string(), json!(30))])).unwrap();
    let sent = put.borrow().clone().unwrap();
    assert_eq!(sent["tariff"]["storage_settings"]["reserved_soc"], 30.0);
    assert_eq!(sent["tariff"]["storage_settings"]["mode"], "self-consumption", "the rest of the settings kept");
    assert_eq!(sent["tariff"]["currency"]["code"], "EUR");
    assert!(e.act("battery/reserve", "generic.number", "set", &State::from_iter([("value".to_string(), json!(150))])).is_err());
    assert!(e.act("production", "energy.power", "set", &State::new()).is_err());
}

fn serde_json(body: &[u8]) -> Value {
    breezone_module_sdk::serde_json::from_slice(body).unwrap()
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    metered("https://192.168.1.50", "122238082690");
    metered("https://10.0.0.50", "999999999999");
    enlighten();
    // Installation A got its token.
    let a = source("192.168.1.50");
    a.read().unwrap();
    let store_a = testing::swap_store(HashMap::new());
    assert!(store_a.contains_key("token:122238082690"));
    // Installation B, its own store: it asks its own token, for its own gateway, and reads only it.
    let before = testing::requests().len();
    let b: Enphase = testing::open(json!({"host": "10.0.0.50"}), Some(json!({"token": "b.token.only"})));
    let d = b.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("999999999999"));
    b.read().unwrap();
    let after = &testing::requests()[before..];
    assert!(after.iter().all(|r| r.contains("10.0.0.50")), "{after:?}");
    assert_eq!(host::store_get("token:122238082690"), None, "A's token is not in B's store");
}

#[test]
fn the_diagnostic_has_no_secret() {
    testing::reset();
    metered("https://192.168.1.50", "122238082690");
    enlighten();
    let e = source("192.168.1.50");
    let d = e.diagnostic().unwrap().to_string();
    assert!(!d.contains(TOKEN) && !d.contains("secret") && !d.contains("me@example.com") && !d.contains("122238082690"), "{d}");
    assert!(d.contains("\"batteries\":1"));
}
