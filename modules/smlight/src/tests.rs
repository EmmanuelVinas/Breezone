use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::rc::Rc;

/// As an SLZB-MR1 answers (pysmlight's fixtures), with two radios.
fn info(mac: &str) -> Value {
    json!({"Info": {
        "wifi_mode": 0, "coord_mode": 0, "device_ip": "192.168.1.62", "fw_channel": "dev", "hostname": "SLZB-MR1",
        "MAC": mac, "model": "SLZB-MR1", "sw_version": "v2.7.1", "zb_hw": "EFR32MG21", "zb_version": 20240510, "zb_type": 0,
        "radios": [
            {"chip_index": 0, "zb_hw": "EFR32MG21", "zb_version": 20240510, "zb_type": 0, "zb_channel": 1},
            {"chip_index": 1, "zb_hw": "CC2652P7", "zb_version": 20240716, "zb_type": 2, "zb_channel": 1}
        ]
    }})
}

#[derive(Default)]
struct Adapter {
    leds_off: RefCell<bool>,
    night: RefCell<bool>,
    commands: RefCell<Vec<String>>,
}

/// A fake adapter at `ip`, asking `user:password` when given.
fn adapter(ip: &str, mac: &str, auth: Option<&str>) -> Rc<Adapter> {
    let a = Rc::new(Adapter::default());
    let expected = auth.map(|a| format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(a)));
    let allowed = move |headers: &[(&str, &str)]| expected.as_deref().is_none_or(|e| headers.iter().any(|(k, v)| *k == "Authorization" && *v == e));
    let denied = || Answer { status: 401, headers: vec![], body: b"401 Unauthorized".to_vec() };
    let ok = |body: String| Answer { status: 200, headers: vec![], body: body.into_bytes() };
    let (al, i) = (allowed.clone(), info(mac));
    testing::respond("GET", &format!("http://{ip}/ha_info"), move |h, _| if al(h) { ok(i.to_string()) } else { denied() });
    let (al, me) = (allowed.clone(), a.clone());
    testing::respond("GET", &format!("http://{ip}/ha_sensors"), move |h, _| {
        if !al(h) {
            return denied();
        }
        ok(json!({"Sensors": {
            "esp32_temp": "39.44", "zb_temp": "35.76", "zb_temp2": 34.2, "uptime": 700, "socket_uptime": 120, "ram_usage": 91,
            "ethernet": true, "wifi_connected": false, "disable_leds": *me.leds_off.borrow(), "night_mode": *me.night.borrow()
        }})
        .to_string())
    });
    let (al, me) = (allowed.clone(), a.clone());
    testing::respond("GET", &format!("http://{ip}/api2"), move |h, _| {
        if !al(h) {
            return denied();
        }
        me.commands.borrow_mut().push("cmd".into());
        ok("ok".into())
    });
    let me = a.clone();
    testing::respond("POST", &format!("http://{ip}/settings/saveParams"), move |h, body| {
        if !allowed(h) {
            return denied();
        }
        let body = String::from_utf8_lossy(body).to_string();
        assert!(h.contains(&("Content-Type", "application/x-www-form-urlencoded")));
        assert!(body.starts_with("pageId=8&") && body.ends_with("&ha=true"), "{body}");
        for kv in body.split('&') {
            match kv {
                "disableLeds=on" => *me.leds_off.borrow_mut() = true,
                "disableLeds=off" => *me.leds_off.borrow_mut() = false,
                "nightMode=on" => *me.night.borrow_mut() = true,
                "nightMode=off" => *me.night.borrow_mut() = false,
                _ => {}
            }
        }
        ok("ok".into())
    });
    a
}

fn open(config: Value, secret: Option<Value>) -> Smlight {
    Smlight::open(config, secret).unwrap()
}

fn get<'a>(states: &'a [(String, State)], r: &str) -> &'a State {
    &states.iter().find(|(x, _)| x == r).unwrap_or_else(|| panic!("{r}")).1
}

#[test]
fn an_adapter_its_radios_and_its_state() {
    testing::reset();
    adapter("10.0.0.20", "DD:88:FC:AA:EE:FF", None);
    let s = open(json!({"host": "10.0.0.20", "device_id": "dd88fcaaeeff"}), None);
    let d = s.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref(), d.identity.as_deref()), ("SMLIGHT SLZB-MR1", Some("v2.7.1"), Some("dd88fcaaeeff")));
    let names: Vec<String> = d.devices.iter().map(|d| format!("{}={}", d.reference, d.name)).collect();
    assert_eq!(
        names,
        [
            "radio0=SLZB-MR1 – EFR32MG21 (coordinateur Zigbee)",
            "radio1=SLZB-MR1 – CC2652P7 (Thread)",
            "core=SLZB-MR1 – processeur",
            "client=SLZB-MR1 – client connecté",
            "link=SLZB-MR1 – réseau",
            "leds=SLZB-MR1 – voyants",
            "night=SLZB-MR1 – voyants en mode nuit",
            "restart=SLZB-MR1 – redémarrer",
            "radio0_restart=SLZB-MR1 – redémarrer la radio 1",
            "radio1_restart=SLZB-MR1 – redémarrer la radio 2",
        ]
    );
    let r = s.read().unwrap();
    assert_eq!(Value::Object(get(&r, "radio0").clone()), json!({"temperature": 35.8}), "sent as text");
    assert_eq!(Value::Object(get(&r, "radio1").clone()), json!({"temperature": 34.2}));
    assert_eq!(Value::Object(get(&r, "core").clone()), json!({"temperature": 39.4}));
    assert_eq!(get(&r, "client")["code"], json!("yes"));
    assert_eq!(get(&r, "link")["text"], json!("Ethernet"));
    assert_eq!((get(&r, "leds")["on"].clone(), get(&r, "night")["on"].clone()), (json!(true), json!(false)));
    let diag = s.diagnostic().unwrap();
    assert_eq!(diag["radios"][1], json!({"chip": "CC2652P7", "firmware": 20240716, "role": "Thread"}));
}

#[test]
fn restarts_and_lights() {
    testing::reset();
    let a = adapter("10.0.0.20", "DD:88:FC:AA:EE:FF", None);
    let s = open(json!({"host": "10.0.0.20"}), None);
    s.describe().unwrap();
    s.act("restart", "generic.button", "press", &State::new()).unwrap();
    s.act("radio0_restart", "generic.button", "press", &State::new()).unwrap();
    s.act("radio1_restart", "generic.button", "press", &State::new()).unwrap();
    let asked: Vec<String> = testing::requests().into_iter().filter(|r| r.contains("/api2")).collect();
    assert_eq!(
        asked,
        ["GET http://10.0.0.20/api2?action=4&cmd=3", "GET http://10.0.0.20/api2?action=4&cmd=1", "GET http://10.0.0.20/api2?action=4&cmd=1&idx=1"],
        "as pysmlight sends them: no idx for the first radio"
    );
    assert_eq!(a.commands.borrow().len(), 3);
    let on = |b: bool| json!({"on": b}).as_object().unwrap().clone();
    s.act("leds", "generic.switch", "set", &on(false)).unwrap();
    s.act("night", "generic.switch", "set", &on(true)).unwrap();
    let r = s.read().unwrap();
    assert_eq!((get(&r, "leds")["on"].clone(), get(&r, "night")["on"].clone()), (json!(false), json!(true)));
    assert_eq!(testing::changed_count(), 5);
    assert!(matches!(s.act("leds", "generic.switch", "set", &State::new()), Err(Error::Invalid(_))));
    assert!(matches!(s.act("radioX_restart", "generic.button", "press", &State::new()), Err(Error::Unsupported(_))));
}

#[test]
fn its_web_interface_password() {
    testing::reset();
    adapter("10.0.0.21", "DD:88:FC:00:00:01", Some("admin:secret"));
    let without = open(json!({"host": "10.0.0.21"}), None);
    assert!(matches!(without.describe(), Err(Error::Invalid(e)) if e.contains("interface web")));
    let wrong = open(json!({"host": "10.0.0.21", "username": "admin"}), Some(json!({"password": "nope"})));
    assert!(matches!(wrong.describe(), Err(Error::Invalid(_))));
    let right = open(json!({"host": "10.0.0.21", "username": "admin"}), Some(json!({"password": "secret"})));
    assert_eq!(right.describe().unwrap().identity.as_deref(), Some("dd88fc000001"));
    right.act("night", "generic.switch", "set", &json!({"on": true}).as_object().unwrap().clone()).unwrap();
    assert!(!right.diagnostic().unwrap().to_string().contains("secret"));
}

#[test]
fn an_old_firmware_is_asked_to_be_updated() {
    testing::reset();
    testing::answer("GET", "http://10.0.0.22/ha_info", 404, "Not found");
    let s = open(json!({"host": "10.0.0.22"}), None);
    assert!(matches!(s.describe(), Err(Error::Unsupported(e)) if e.contains("mettez-le à jour")));
}

#[test]
fn one_radio_before_2_5_and_on_wifi() {
    testing::reset();
    testing::answer_json(
        "GET",
        "http://10.0.0.23/ha_info",
        &json!({"Info": {"MAC": "DD:88:FC:AA:EE:00", "model": "SLZB-06P10", "sw_version": "v2.3.6", "zb_hw": "CC2674P10", "zb_version": 20240315, "zb_type": 0}}),
    );
    testing::answer_json(
        "GET",
        "http://10.0.0.23/ha_sensors",
        &json!({"Sensors": {"esp32_temp": 41.0, "zb_temp": 36.0, "uptime": 5, "socket_uptime": 0, "ethernet": false, "wifi_connected": true}}),
    );
    let s = open(json!({"host": "10.0.0.23"}), None);
    let refs: Vec<String> = s.describe().unwrap().devices.into_iter().map(|d| d.reference).collect();
    assert_eq!(refs, ["radio0", "core", "client", "link", "leds", "night", "restart", "radio0_restart"]);
    let r = s.read().unwrap();
    assert_eq!((get(&r, "client")["code"].clone(), get(&r, "link")["text"].clone()), (json!("no"), json!("Wi-Fi")));
    assert!(!r.iter().any(|(x, _)| x == "leds"), "not said: not shown as off");
}

#[test]
fn found_by_the_network_search() {
    testing::reset();
    adapter("10.0.0.20", "DD:88:FC:AA:EE:FF", None);
    let f = Smlight::identify("10.0.0.20", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref(), f.firmware.as_deref()), ("SMLIGHT SLZB-MR1", Some("dd88fcaaeeff"), Some("v2.7.1")));
    // Behind its password: only when it announced itself.
    adapter("10.0.0.21", "DD:88:FC:00:00:01", Some("admin:secret"));
    assert!(Smlight::identify("10.0.0.21", None).is_none());
    assert!(Smlight::identify("10.0.0.21", Some(&json!({"service": "_slzb-06._tcp"}))).unwrap().note.is_some());
    testing::answer_json("GET", "http://10.0.0.24/ha_info", &json!({"Info": {"model": "SomethingElse"}}));
    assert!(Smlight::identify("10.0.0.24", None).is_none());
}

/// Two homes, each with its adapter (at the same address on their own network, one asking a
/// password): each source reads only its own, never takes the other for it, never shows a password.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    adapter("10.0.0.20", "DD:88:FC:AA:EE:FF", None);
    let mine = open(json!({"host": "10.0.0.20", "device_id": "DD:88:FC:AA:EE:FF"}), None);
    assert_eq!(mine.describe().unwrap().identity.as_deref(), Some("dd88fcaaeeff"));
    // Another adapter now answers at that address: refused, not read as ours.
    adapter("10.0.0.20", "DD:88:FC:00:00:03", None);
    let mine = open(json!({"host": "10.0.0.20", "device_id": "dd88fcaaeeff"}), None);
    assert!(matches!(mine.read(), Err(Error::Unreachable(e)) if e.contains("address changed")));
    // The other home's, behind its password.
    adapter("10.0.0.20", "DD:88:FC:00:00:02", Some("them:theirs"));
    let theirs = open(json!({"host": "10.0.0.20", "username": "them", "device_id": "dd88fc000002"}), Some(json!({"password": "theirs"})));
    assert!(theirs.read().is_ok());
    assert!(matches!(mine.read(), Err(Error::Invalid(_))), "our source has not their password");
    assert!(!theirs.diagnostic().unwrap().to_string().contains("theirs"));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["discovery"]["mdns"][0]["service"], "_slzb-06._tcp");
}
