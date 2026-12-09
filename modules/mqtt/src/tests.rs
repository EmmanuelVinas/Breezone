use super::*;
use breezone_module_sdk::{serde_json, testing};
use discovery::render;

const MANIFEST: &str = include_str!("../manifest.json");

type Retained = Vec<(&'static str, Value)>;

/// The filters of a SUBSCRIBE.
fn filters(data: &[u8]) -> Vec<String> {
    // After the fixed header (its remaining length on 1 to 4 bytes) and the packet id.
    let length_bytes = data[1..].iter().position(|b| b & 0x80 == 0).unwrap() + 1;
    let (mut at, mut out) = (1 + length_bytes + 2, vec![]);
    while at + 2 <= data.len() {
        let size = usize::from(u16::from_be_bytes([data[at], data[at + 1]]));
        out.push(String::from_utf8(data[at + 2..at + 2 + size].to_vec()).unwrap());
        at += 3 + size;
    }
    out
}

fn matches(filter: &str, topic: &str) -> bool {
    if let Some(head) = filter.strip_suffix("#") {
        return topic.starts_with(head);
    }
    let (f, t): (Vec<&str>, Vec<&str>) = (filter.split('/').collect(), topic.split('/').collect());
    f.len() == t.len() && f.iter().zip(&t).all(|(a, b)| *a == "+" || a == b)
}

fn payload(v: &Value) -> Vec<u8> {
    match v {
        Value::String(s) => s.clone().into_bytes(),
        Value::Null => vec![],
        v => v.to_string().into_bytes(),
    }
}

/// A broker on the bench: each TCP subscription (odd numbers: the even ones are the beats) gets
/// the retained messages of its broker, in two pieces each to try the reassembly.
fn brokers(list: Vec<Retained>, refuse: bool) {
    testing::answer_sent(move |subscription, data| {
        let retained = &list[((subscription as usize).saturating_sub(1) / 2).min(list.len() - 1)];
        match data.first().map(|b| b >> 4) {
            Some(1) => vec![vec![0x20, 2, 0, if refuse { 5 } else { 0 }]],
            Some(8) => {
                let wanted = filters(data);
                let mut out = vec![vec![0x90, 3, data[2], data[3], 0]];
                for (topic, v) in retained.iter().filter(|(t, _)| wanted.iter().any(|f| matches(f, t))) {
                    let p = packet::publish(topic, &payload(v), true);
                    let (a, b) = p.split_at(p.len() / 2);
                    out.push(a.to_vec());
                    out.push(b.to_vec());
                }
                out
            }
            _ => vec![],
        }
    });
}

fn open(retained: Retained) -> Mqtt {
    testing::reset();
    brokers(vec![retained], false);
    testing::open(json!({"host": "192.168.1.30"}), None)
}

/// What the module published (topic, payload), after the connection.
fn published() -> Vec<(String, String)> {
    testing::sent()
        .iter()
        .filter(|(_, d)| d[0] >> 4 == 3)
        .map(|(_, d)| {
            let size = usize::from(u16::from_be_bytes([d[2], d[3]]));
            (String::from_utf8(d[4..4 + size].to_vec()).unwrap(), String::from_utf8(d[4 + size..].to_vec()).unwrap())
        })
        .filter(|(t, _)| t != "homeassistant/status")
        .collect()
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn plug() -> Retained {
    let device = json!({"ids": ["prise_bureau"], "name": "Prise bureau", "mf": "Maison"});
    vec![
        ("homeassistant/switch/prise_bureau/relay/config", json!({"name": null, "uniq_id": "pb_relay", "~": "maison/prise", "stat_t": "~/state", "cmd_t": "~/set", "dev": device})),
        (
            "homeassistant/sensor/prise_bureau/power/config",
            json!({"name": "Puissance", "dev_cla": "power", "unit_of_meas": "W", "stat_t": "maison/prise/sensor", "val_tpl": "{{ value_json.power }}", "dev": device}),
        ),
        (
            "homeassistant/sensor/prise_bureau/energy/config",
            json!({"name": "Énergie", "dev_cla": "energy", "unit_of_meas": "Wh", "stat_t": "maison/prise/sensor", "val_tpl": "{{ value_json['energy'] | float }}", "dev": device}),
        ),
        ("maison/prise/state", json!("ON")),
        ("maison/prise/sensor", json!({"power": 42.5, "energy": 1500})),
    ]
}

#[test]
fn a_plug_with_its_meters() {
    let m = open(plug());
    let described = m.describe().unwrap();
    assert_eq!(described.devices.len(), 1);
    let d = &described.devices[0];
    assert_eq!((d.reference.as_str(), d.kind.as_str(), d.name.as_str()), ("prise_bureau", "switch.relay", "Prise bureau"));
    assert_eq!(d.traits, vec!["switch.relay@1", "energy.meter@1", "energy.power@1"]);
    let s = &testing::check(&m, MANIFEST)["prise_bureau"];
    assert_eq!((&s["on"], &s["power"], &s["energy_in"]), (&json!(true), &json!(42.5), &json!(1.5)));

    m.act("prise_bureau", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(published(), vec![("maison/prise/set".to_string(), "OFF".to_string())]);

    let state = packet::publish("maison/prise/state", b"OFF", false);
    m.on_message(1, &state).unwrap();
    assert_eq!(testing::check(&m, MANIFEST)["prise_bureau"]["on"], false);
    assert!(testing::changed_count() > 0);
}

#[test]
fn it_says_it_is_there_once_subscribed() {
    open(plug()).read().unwrap();
    let sent = testing::sent();
    let status = sent.iter().position(|(_, d)| d[0] >> 4 == 3).unwrap();
    let subscriptions: Vec<Vec<String>> = sent.iter().filter(|(_, d)| d[0] == 0x82).map(|(_, d)| filters(d)).collect();
    assert_eq!(subscriptions[0], vec!["homeassistant/#", "zwave/bridge/#", "zwave/nodes/+"]);
    assert!(subscriptions[1].contains(&"maison/prise/state".to_string()) && subscriptions[1].contains(&"maison/prise/sensor".to_string()));
    assert!(sent[status].1.ends_with(b"homeassistant/statusonline"));
}

#[test]
fn a_light_of_json_schema() {
    let m = open(vec![
        (
            "homeassistant/light/0x01/light/config",
            json!({"schema": "json", "name": null, "stat_t": "z/lampe", "cmd_t": "z/lampe/set", "brightness": true, "brightness_scale": 254,
                "sup_clrm": ["color_temp", "xy"], "min_mirs": 153, "max_mirs": 454, "dev": {"ids": ["lampe_0x01"], "name": "Lampe"}}),
        ),
        ("z/lampe", json!({"state": "ON", "brightness": 127, "color_temp": 250})),
    ]);
    let s = &testing::check(&m, MANIFEST)["lampe_0x01"];
    assert_eq!((&s["on"], &s["brightness"], &s["color_temp"]), (&json!(true), &json!(50), &json!(4000)));
    assert_eq!((&s["color_temp_min"], &s["color_temp_max"]), (&json!(2200), &json!(6540)));
    m.act("lampe_0x01", "light", "set", &params(json!({"on": true, "brightness": 100, "color_temp": 2700}))).unwrap();
    let (topic, sent) = &published()[0];
    assert_eq!(topic, "z/lampe/set");
    assert_eq!(serde_json::from_str::<Value>(sent).unwrap(), json!({"state": "ON", "brightness": 254, "color_temp": 370}));
}

#[test]
fn a_light_of_separate_topics() {
    let m = open(vec![
        (
            "homeassistant/light/salon/config",
            json!({"name": "Salon", "stat_t": "salon/on", "cmd_t": "salon/on/set", "bri_stat_t": "salon/bri", "bri_cmd_t": "salon/bri/set", "pl_on": "1", "pl_off": "0", "on_cmd_type": "brightness"}),
        ),
        ("salon/on", json!("1")),
        ("salon/bri", json!("255")),
    ]);
    let s = &testing::check(&m, MANIFEST)["light_salon"];
    assert_eq!((&s["on"], &s["brightness"]), (&json!(true), &json!(100)));
    m.act("light_salon", "light", "set", &params(json!({"on": true, "brightness": 20}))).unwrap();
    m.act("light_salon", "light", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(published(), vec![("salon/bri/set".into(), "51".into()), ("salon/on/set".into(), "0".into())]);
}

/// The format by device: shared options, then the components.
fn weather_station() -> Retained {
    vec![
        (
            "homeassistant/device/station/config",
            json!({"dev": {"ids": "station", "name": "Station"}, "o": {"name": "maison"}, "stat_t": "station/state", "avty_t": "station/status",
            "cmps": {
                "t": {"p": "sensor", "dev_cla": "temperature", "unit_of_meas": "°F", "val_tpl": "{{ value_json.temp }}"},
                "h": {"p": "sensor", "dev_cla": "humidity", "unit_of_meas": "%", "val_tpl": "{{ value_json.hum }}"},
                "b": {"p": "sensor", "dev_cla": "battery", "unit_of_meas": "%", "val_tpl": "{{ value_json.bat }}"},
                "m": {"p": "binary_sensor", "dev_cla": "motion", "val_tpl": "{{ value_json.motion }}"},
                "r": {"p": "sensor", "name": "Signal", "unit_of_meas": "dBm", "val_tpl": "{{ value_json.rssi }}"},
                "s": {"p": "siren", "name": "Sirène"}
            }}),
        ),
        ("station/state", json!({"temp": 68, "hum": 40, "bat": 95, "motion": "OFF", "rssi": -60})),
        ("station/status", json!("online")),
    ]
}

#[test]
fn a_device_announced_in_one_message() {
    let m = open(weather_station());
    let described = m.describe().unwrap();
    let found: Vec<(&str, &str)> = described.devices.iter().map(|d| (d.reference.as_str(), d.kind.as_str())).collect();
    assert_eq!(found, vec![("station", "sensor"), ("station/r", "other")], "a siren waits for a trait of its own");
    let s = testing::check(&m, MANIFEST);
    assert_eq!((&s["station"]["temperature"], &s["station"]["humidity"], &s["station"]["battery"]), (&json!(20.0), &json!(40.0), &json!(95.0)));
    assert_eq!(s["station"]["motion"], false);
    assert_eq!((&s["station/r"]["value"], &s["station/r"]["unit"]), (&json!(-60.0), &json!("dBm")));
    assert_eq!(described.devices[1].name, "Station Signal");

    m.on_message(1, &packet::publish("station/status", b"offline", false)).unwrap();
    assert!(!testing::check(&m, MANIFEST).contains_key("station"), "an offline device has no state");
    assert!(m.diagnostic().unwrap()["ignored"].to_string().contains("siren"));
}

#[test]
fn an_entity_comes_and_goes() {
    let m = open(plug());
    m.describe().unwrap();
    m.on_message(1, &packet::publish("homeassistant/binary_sensor/porte/config", br#"{"name":"Porte","dev_cla":"door","stat_t":"porte/state"}"#, true)).unwrap();
    let last = testing::sent().last().unwrap().1.clone();
    assert_eq!(filters(&last), vec!["porte/state"], "its topic is subscribed to");
    m.on_message(1, &packet::publish("porte/state", b"ON", true)).unwrap();
    let s = testing::check(&m, MANIFEST);
    assert_eq!(s["binary_sensor_porte"]["open"], true);

    m.on_message(1, &packet::publish("homeassistant/binary_sensor/porte/config", b"", true)).unwrap();
    assert!(m.describe().unwrap().devices.iter().all(|d| d.reference != "binary_sensor_porte"));
}

#[test]
fn a_thermostat() {
    let m = open(vec![
        (
            "homeassistant/climate/chambre/config",
            json!({"name": "Chambre", "dev": {"ids": ["th1"], "name": "Thermostat"}, "modes": ["off", "heat"],
                "curr_temp_t": "th/temp", "temp_stat_t": "th/target", "temp_cmd_t": "th/target/set", "mode_stat_t": "th/mode", "mode_cmd_t": "th/mode/set",
                "act_t": "th/action", "min_temp": 5, "max_temp": 30, "temp_step": 0.5}),
        ),
        ("th/temp", json!("19.2")),
        ("th/target", json!("21")),
        ("th/mode", json!("heat")),
        ("th/action", json!("heating")),
    ]);
    let s = &testing::check(&m, MANIFEST)["th1"];
    assert_eq!((&s["on"], &s["room_temp"], &s["setpoint"], &s["mode"], &s["demand"]), (&json!(true), &json!(19.2), &json!(21.0), &json!("heating"), &json!(true)));
    m.act("th1", "climate.zone", "set", &params(json!({"setpoint": 22.3}))).unwrap();
    m.act("th1", "climate.zone", "set", &params(json!({"on": false}))).unwrap();
    assert!(m.act("th1", "climate.zone", "set", &params(json!({"mode": "cooling"}))).is_err(), "it only heats");
    assert_eq!(published(), vec![("th/target/set".into(), "22.5".into()), ("th/mode/set".into(), "off".into())]);
}

#[test]
fn a_shutter() {
    let m = open(vec![
        ("homeassistant/cover/volet/config", json!({"name": "Volet", "cmd_t": "volet/cmd", "pos_t": "volet/pos", "set_pos_t": "volet/pos/set", "stat_t": "volet/state"})),
        ("volet/pos", json!("30")),
        ("volet/state", json!("opening")),
    ]);
    let s = &testing::check(&m, MANIFEST)["cover_volet"];
    assert_eq!((&s["position"], &s["moving"], &s["stoppable"]), (&json!(30), &json!("opening"), &json!(true)));
    m.act("cover_volet", "cover.position", "set", &params(json!({"position": 75}))).unwrap();
    m.act("cover_volet", "cover.position", "stop", &State::new()).unwrap();
    assert_eq!(published(), vec![("volet/pos/set".into(), "75".into()), ("volet/cmd".into(), "STOP".into())]);
}

#[test]
fn the_presses_of_a_remote() {
    let m = open(vec![
        (
            "homeassistant/device_automation/tel/b1/config",
            json!({"atype": "trigger", "t": "tel/action", "type": "button_short_press", "stype": "button_1", "pl": "1_single", "dev": {"ids": ["tel"], "name": "Télécommande"}}),
        ),
        (
            "homeassistant/device_automation/tel/b2/config",
            json!({"atype": "trigger", "t": "tel/action", "type": "button_double_press", "stype": "button_2", "pl": "2_double", "dev": {"ids": ["tel"], "name": "Télécommande"}}),
        ),
    ]);
    let d = m.describe().unwrap();
    assert_eq!((d.devices[0].reference.as_str(), d.devices[0].kind.as_str()), ("tel", "remote"));
    assert_eq!(testing::check(&m, MANIFEST)["tel"]["buttons"], 2);
    m.on_message(1, &packet::publish("tel/action", b"2_double", false)).unwrap();
    m.on_message(1, &packet::publish("tel/action", b"3_hold", false)).unwrap();
    assert_eq!(testing::presses(), vec![("tel".to_string(), 2, "double".to_string())]);
}

#[test]
fn numbers_choices_and_buttons() {
    let m = open(vec![
        (
            "homeassistant/number/vmc/speed/config",
            json!({"name": "Vitesse", "stat_t": "vmc/speed", "cmd_t": "vmc/speed/set", "cmd_tpl": "{\"speed\": {{ value }}}", "min": 0, "max": 3}),
        ),
        ("homeassistant/select/vmc/mode/config", json!({"name": "Mode", "stat_t": "vmc/mode", "cmd_t": "vmc/mode/set", "ops": ["auto", "boost"]})),
        ("homeassistant/button/vmc/reset/config", json!({"name": "Filtre changé", "cmd_t": "vmc/reset"})),
        ("vmc/speed", json!("2")),
        ("vmc/mode", json!("auto")),
    ]);
    let s = testing::check(&m, MANIFEST);
    assert_eq!((&s["number_speed"]["value"], &s["number_speed"]["max"]), (&json!(2.0), &json!(3.0)));
    assert_eq!(s["select_mode"]["options"], json!(["auto", "boost"]));
    m.act("number_speed", "generic.number", "set", &params(json!({"value": 9}))).unwrap();
    m.act("select_mode", "generic.select", "set", &params(json!({"value": "boost"}))).unwrap();
    assert!(m.act("select_mode", "generic.select", "set", &params(json!({"value": "turbo"}))).is_err());
    m.act("button_reset", "generic.button", "press", &State::new()).unwrap();
    assert_eq!(published(), vec![("vmc/speed/set".into(), "{\"speed\": 3}".into()), ("vmc/mode/set".into(), "boost".into()), ("vmc/reset".into(), "PRESS".into())]);
}

fn zigbee2mqtt_plug() -> Retained {
    vec![
        (
            "homeassistant/switch/0xa4c1/switch/config",
            json!({"name": null, "stat_t": "zigbee2mqtt/prise", "val_tpl": "{{ value_json.state }}", "cmd_t": "zigbee2mqtt/prise/set", "pl_on": "ON", "pl_off": "OFF",
                "o": {"name": "Zigbee2MQTT"}, "dev": {"ids": ["zigbee2mqtt_0xa4c1"], "name": "prise", "via_device": "zigbee2mqtt_bridge_0x00"}}),
        ),
        ("zigbee2mqtt/prise", json!({"state": "ON"})),
    ]
}

#[test]
fn devices_another_module_drives_are_left_out_unless_asked() {
    let m = open(zigbee2mqtt_plug());
    assert!(m.describe().unwrap().devices.is_empty());
    assert_eq!(m.diagnostic().unwrap()["ignored"][0]["known_firmware"], true);

    testing::reset();
    brokers(vec![zigbee2mqtt_plug()], false);
    let m: Mqtt = testing::open(json!({"host": "192.168.1.30", "keep_known": true}), None);
    assert_eq!(testing::check(&m, MANIFEST)["zigbee2mqtt_0xa4c1"]["on"], true);
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    brokers(vec![plug(), weather_station()], false);
    let home: Mqtt = testing::open(json!({"host": "192.168.1.30"}), None);
    let other: Mqtt = testing::open(json!({"host": "10.0.0.5"}), None);
    let mine: Vec<String> = home.describe().unwrap().devices.into_iter().map(|d| d.reference).collect();
    let theirs: Vec<String> = other.describe().unwrap().devices.into_iter().map(|d| d.reference).collect();
    assert_eq!(mine, vec!["prise_bureau"]);
    assert!(theirs.iter().all(|r| r.starts_with("station")));
    assert!(!testing::check(&other, MANIFEST).contains_key("prise_bureau"));
    assert!(other.act("prise_bureau", "switch.relay", "set", &params(json!({"on": true}))).is_err());

    // A message on one connection never reaches the other source.
    other.on_message(1, &packet::publish("maison/prise/state", b"OFF", false)).unwrap();
    assert_eq!(testing::check(&home, MANIFEST)["prise_bureau"]["on"], true);
    let before = testing::sent().len();
    home.act("prise_bureau", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert!(testing::sent()[before..].iter().all(|(s, _)| *s == 1), "published on its own connection only");
}

#[test]
fn a_refused_user() {
    testing::reset();
    brokers(vec![plug()], true);
    let m: Mqtt = testing::open(json!({"host": "192.168.1.30", "user": "x"}), Some(json!({"password": "y"})));
    assert!(matches!(m.read(), Err(Error::Invalid(_))));
}

#[test]
fn a_silent_broker_is_unreachable() {
    testing::reset();
    let m: Mqtt = testing::open(json!({"host": "192.168.1.30"}), None);
    assert!(matches!(m.read(), Err(Error::Unreachable(_))));
}

#[test]
fn addresses_as_typed() {
    assert_eq!(address("192.168.1.2").unwrap(), "tcp://192.168.1.2:1883");
    assert_eq!(address("mqtt://nas.local:1884/").unwrap(), "tcp://nas.local:1884");
    assert!(matches!(address("mqtts://nas.local"), Err(Error::Invalid(_))));
    assert!(address(" ").is_err());
}

#[test]
fn recognised_on_the_network() {
    testing::reset();
    testing::answer_exchange("tcp://192.168.1.30:1883", vec![0x20, 2, 0, 0]);
    assert_eq!(Mqtt::identify("192.168.1.30", None).unwrap().model, "MQTT");
    testing::answer_exchange("tcp://192.168.1.31:1883", b"HTTP".to_vec());
    assert!(Mqtt::identify("192.168.1.31", None).is_none());
}

#[test]
fn templates() {
    let p = br#"{"a": {"b": [1, 2.55]}, "s": "ON"}"#;
    assert_eq!(render(None, b" 12 "), Some(json!("12")));
    assert_eq!(render(Some("{{ value_json.a.b[1] | round(1) }}"), p), Some(json!(2.6)));
    assert_eq!(render(Some("{{ value_json['s'] | lower }}"), p), Some(json!("on")));
    assert_eq!(render(Some("{{ value | int }}"), b"7.9"), Some(json!(7)));
    assert_eq!(render(Some("{{ value_json.missing }}"), p), None);
    assert_eq!(render(Some("{{ value_json | tojson }}"), p), None);
    // The templates of zwave-bridge.
    let level = br#"{"time": 1, "value": 40}"#;
    assert_eq!(render(Some("{{ 'ON' if value_json.s else 'OFF' }}"), p), Some(json!("ON")));
    assert_eq!(render(Some("{{ 'ON' if value_json.value else 'OFF' }}"), br#"{"value": false}"#), Some(json!("OFF")));
    assert_eq!(render(Some("{{ 'ON' if value_json.value > 0 else 'OFF' }}"), level), Some(json!("ON")));
    assert_eq!(render(Some("{{ 'ON' if value_json.value != 0 else 'OFF' }}"), br#"{"value": 0}"#), Some(json!("OFF")));
    assert_eq!(render(Some("{{ [value_json.value, 99] | min }}"), br#"{"value": 255}"#), Some(json!(99.0)));
    assert_eq!(render(Some("{{ 'a|b' if value == 'x' else 'c' }}"), b"x"), Some(json!("a|b")));
}

#[test]
fn a_fan_and_a_lock() {
    let m = open(vec![
        (
            "homeassistant/fan/plafond/config",
            json!({"name": "Plafond", "cmd_t": "fan/on/set", "stat_t": "fan/on", "pct_cmd_t": "fan/speed/set", "pct_stat_t": "fan/speed", "spd_rng_min": 1, "spd_rng_max": 3,
                "pr_mode_cmd_t": "fan/preset/set", "pr_mode_stat_t": "fan/preset", "pr_modes": ["nature", "sleep"], "osc_cmd_t": "fan/osc/set", "osc_stat_t": "fan/osc",
                "dir_cmd_t": "fan/dir/set", "dir_stat_t": "fan/dir"}),
        ),
        ("homeassistant/lock/entree/config", json!({"name": "Entrée", "cmd_t": "lock/set", "stat_t": "lock/state", "pl_open": "OPEN"})),
        ("fan/on", json!("ON")),
        ("fan/speed", json!("2")),
        ("fan/preset", json!("sleep")),
        ("fan/osc", json!("oscillate_off")),
        ("fan/dir", json!("reverse")),
        ("lock/state", json!("UNLOCKED")),
    ]);
    let d = m.describe().unwrap();
    let kinds: Vec<(&str, &str)> = d.devices.iter().map(|d| (d.reference.as_str(), d.kind.as_str())).collect();
    assert_eq!(kinds, vec![("fan_plafond", "fan"), ("lock_entree", "lock")]);
    let s = testing::check(&m, MANIFEST);
    let fan = &s["fan_plafond"];
    assert_eq!((&fan["on"], &fan["speed"], &fan["preset"], &fan["oscillating"], &fan["direction"]), (&json!(true), &json!(67), &json!("sleep"), &json!(false), &json!("reverse")));
    assert_eq!(fan["presets"], json!(["nature", "sleep"]));
    let lock = &s["lock_entree"];
    assert_eq!((&lock["locked"], &lock["status"], &lock["openable"]), (&json!(false), &json!("unlocked"), &json!(true)));

    m.act("fan_plafond", "fan", "set", &params(json!({"on": true, "speed": 100}))).unwrap();
    m.act("fan_plafond", "fan", "set", &params(json!({"oscillating": true, "direction": "forward"}))).unwrap();
    assert!(m.act("fan_plafond", "fan", "set", &params(json!({"preset": "turbo"}))).is_err());
    m.act("lock_entree", "lock", "set", &params(json!({"locked": true}))).unwrap();
    m.act("lock_entree", "lock", "open", &State::new()).unwrap();
    assert_eq!(
        published(),
        vec![
            ("fan/speed/set".into(), "3".into()),
            ("fan/osc/set".into(), "oscillate_on".into()),
            ("fan/dir/set".into(), "forward".into()),
            ("lock/set".into(), "LOCK".into()),
            ("lock/set".into(), "OPEN".into())
        ]
    );
}

/// What zwave-bridge 0.2.2 keeps on the broker for a switch (node 2) and a dead sensor (node 3).
fn zwave() -> Retained {
    let switch = json!({"name": "Binary Switch current", "unique_id": "zwave_c0ffee01_2_binary_switch_current", "object_id": "zwave_c0ffee01_2_binary_switch_current",
        "state_topic": "zwave/nodes/2/binary_switch/current", "availability_topic": "zwave/bridge/state", "command_topic": "zwave/nodes/2/binary_switch/current/set",
        "value_template": "{{ 'ON' if value_json.value else 'OFF' }}", "payload_on": "ON", "payload_off": "OFF",
        "device": {"identifiers": ["zwave_c0ffee01_2"], "name": "Prise salon", "via_device": "zwave_c0ffee01_controller", "sw_version": "7.1"}});
    let dimmer = json!({"name": "Multilevel Switch current", "unique_id": "zwave_c0ffee01_4_multilevel_switch_current", "state_topic": "zwave/nodes/4/multilevel_switch/current",
        "availability_topic": "zwave/bridge/state", "command_topic": "zwave/nodes/4/multilevel_switch/current/set", "state_value_template": "{{ 'ON' if value_json.value > 0 else 'OFF' }}",
        "brightness_state_topic": "zwave/nodes/4/multilevel_switch/current", "brightness_value_template": "{{ [value_json.value, 99] | min }}",
        "brightness_command_topic": "zwave/nodes/4/multilevel_switch/current/set", "brightness_scale": 99, "on_command_type": "brightness", "payload_on": "ON", "payload_off": "OFF",
        "device": {"identifiers": ["zwave_c0ffee01_4"], "name": "Variateur"}});
    let motion = json!({"name": "Home Security Motion sensor status", "unique_id": "zwave_c0ffee01_3_motion", "state_topic": "zwave/nodes/3/notification/home_security_motion_sensor_status",
        "availability_topic": "zwave/bridge/state", "value_template": "{{ 'ON' if value_json.value != 0 else 'OFF' }}", "device_class": "motion",
        "device": {"identifiers": ["zwave_c0ffee01_3"], "name": "Couloir"}});
    vec![
        ("homeassistant/switch/zwave_c0ffee01_2/binary_switch_current/config", switch),
        ("homeassistant/light/zwave_c0ffee01_4/multilevel_switch_current/config", dimmer),
        ("homeassistant/binary_sensor/zwave_c0ffee01_3/motion/config", motion),
        ("zwave/bridge/state", json!("online")),
        ("zwave/bridge/info", json!({"home_id": "c0ffee01", "node_id": 1, "nodes": [2, 3, 4], "version": "0.2.2"})),
        ("zwave/nodes/2", json!({"id": 2, "status": "alive", "protocol": {"listening": true}, "neighbors": [1, 4]})),
        ("zwave/nodes/3", json!({"id": 3, "status": "dead", "protocol": {"listening": false}, "neighbors": [2]})),
        ("zwave/nodes/4", json!({"id": 4, "status": "alive", "protocol": {"listening": true}, "neighbors": [1, 2]})),
        ("zwave/nodes/2/binary_switch/current", json!({"time": 1, "label": "Current value", "value": true})),
        ("zwave/nodes/4/multilevel_switch/current", json!({"time": 1, "label": "Current value", "value": 255})),
        ("zwave/nodes/3/notification/home_security_motion_sensor_status", json!({"time": 1, "value": 8, "state": "Motion detection"})),
    ]
}

#[test]
fn a_zwave_network() {
    let m = open(zwave());
    let d = m.describe().unwrap();
    let found: Vec<(&str, &str)> = d.devices.iter().map(|x| (x.reference.as_str(), x.kind.as_str())).collect();
    assert_eq!(found[0], ("zwave", "other"));
    assert!(found.contains(&("zwave_c0ffee01_2", "switch.relay")) && found.contains(&("zwave_c0ffee01_4", "light")), "{found:?}");
    let s = testing::check(&m, MANIFEST);
    assert_eq!(s["zwave_c0ffee01_2"]["on"], true);
    assert_eq!((&s["zwave_c0ffee01_4"]["on"], &s["zwave_c0ffee01_4"]["brightness"]), (&json!(true), &json!(100)));
    assert_eq!(s["zwave_c0ffee01_3"]["motion"], true);
    let gateway = &s["zwave"];
    assert_eq!((&gateway["online"], &gateway["devices"], &gateway["unavailable"]), (&json!(true), &json!(3), &json!(1)));
    let nodes = gateway["nodes"].as_array().unwrap();
    assert_eq!(nodes[0], json!({"id": "1", "ref": null, "role": "hub", "network": "zwave", "online": true}));
    assert!(nodes.contains(&json!({"id": "2", "ref": "zwave_c0ffee01_2", "role": "router", "network": "zwave", "online": true})));
    assert!(nodes.contains(&json!({"id": "3", "ref": "zwave_c0ffee01_3", "role": "end", "network": "zwave", "online": false})));
    assert!(gateway["links"].as_array().unwrap().contains(&json!({"source": "1", "target": "2"})));

    // A dimmer: its own scale, up to 99.
    m.act("zwave_c0ffee01_4", "light", "set", &params(json!({"brightness": 50}))).unwrap();
    assert_eq!(published().last().unwrap(), &("zwave/nodes/4/multilevel_switch/current/set".to_string(), "50".to_string()));

    // Adding with the PIN of an S2 device, then the bridge's answer.
    m.act("zwave", "network.mesh", "add", &params(json!({"code": "31501"}))).unwrap();
    let (topic, payload) = published().last().unwrap().clone();
    assert_eq!((topic.as_str(), serde_json::from_str::<Value>(&payload).unwrap()), ("zwave/bridge/request/include", json!({"strategy": "requested", "pin": "31501"})));
    assert_eq!(testing::check(&m, MANIFEST)["zwave"]["adding"], "running");
    m.on_message(1, &packet::publish("zwave/bridge/response/include", br#"{"node": 5, "security": ["s2_authenticated"], "security_error": null, "ok": true}"#, false)).unwrap();
    assert_eq!(testing::check(&m, MANIFEST)["zwave"]["adding"], "no");

    // Asked for a PIN it was not given: it says so.
    m.act("zwave", "network.mesh", "add", &params(json!({"code": ""}))).unwrap();
    m.on_message(1, &packet::publish("zwave/bridge/event", br#"{"event": "validate_dsk", "node": 6, "dsk": "xxxxx-18393"}"#, false)).unwrap();
    m.on_message(1, &packet::publish("zwave/bridge/response/include", br#"{"ok": false, "error": "timeout"}"#, false)).unwrap();
    let g = testing::check(&m, MANIFEST)["zwave"].clone();
    assert_eq!((&g["adding"], &g["add_error"]), (&json!("failed"), &json!("PIN")));

    // A dead node is forgotten, a live one is excluded with its button.
    m.act("zwave", "network.mesh", "remove", &params(json!({"node": "zwave_c0ffee01_3"}))).unwrap();
    assert_eq!(published().last().unwrap(), &("zwave/bridge/request/remove_failed".to_string(), r#"{"node":3}"#.to_string()));
    m.act("zwave", "network.mesh", "remove", &params(json!({"node": "zwave_c0ffee01_2"}))).unwrap();
    assert_eq!(published().last().unwrap().0, "zwave/bridge/request/exclude");
    // Excluded: the bridge forgets its record, not its announcements; it shows no more state.
    m.on_message(1, &packet::publish("zwave/nodes/2", b"", true)).unwrap();
    let s = testing::check(&m, MANIFEST);
    assert!(!s.contains_key("zwave_c0ffee01_2") && s.contains_key("zwave_c0ffee01_4"));
    assert!(m.describe().unwrap().devices.iter().any(|d| d.reference == "zwave_c0ffee01_2"), "kept: Breezone keeps its room and its rules");

    // The map of the mesh, by the route of each node's last frame.
    m.act("zwave", "network.mesh", "scan", &State::new()).unwrap();
    assert_eq!(testing::check(&m, MANIFEST)["zwave"]["scanning"], true);
    let topology = json!({"ok": true, "controller": 1, "nodes": [{"id": 2, "neighbors": [1], "route": [], "rssi": -60, "listening": true},
        {"id": 4, "neighbors": [2], "route": [2], "rssi": -90, "listening": true}]});
    m.on_message(1, &packet::publish("zwave/bridge/response/topology", topology.to_string().as_bytes(), false)).unwrap();
    let g = testing::check(&m, MANIFEST)["zwave"].clone();
    assert_eq!(g["scanning"], false);
    assert!(g["scanned_at"].is_number());
    let links = g["links"].as_array().unwrap();
    assert!(links.contains(&json!({"source": "1", "target": "2", "strength": "strong"})), "{links:?}");
    assert!(links.contains(&json!({"source": "2", "target": "4", "strength": "weak"})), "{links:?}");

    // The bridge stops: its devices are unavailable.
    m.on_message(1, &packet::publish("zwave/bridge/state", b"offline", true)).unwrap();
    let s = testing::check(&m, MANIFEST);
    assert_eq!(s["zwave"]["online"], false);
    assert!(!s.contains_key("zwave_c0ffee01_2"));
}

#[test]
fn what_a_zwave_code_asks() {
    assert_eq!(zwave::add_of(" "), Some(("include", json!({"strategy": "requested"}))));
    assert_eq!(zwave::add_of("315 01"), Some(("include", json!({"strategy": "requested", "pin": "31501"}))));
    let qr = format!("90{}", "0".repeat(88));
    assert_eq!(zwave::add_of(&qr).unwrap().0, "provision");
    assert_eq!(zwave::add_of("65326-58454-00492-07015-12556-30608-16453-34222").unwrap().1, json!({"dsk": "65326-58454-00492-07015-12556-30608-16453-34222"}));
    for bad in ["1234", "abcde", "90abc", "MT:Y.K9042C00KA0648G00"] {
        assert!(zwave::add_of(bad).is_none(), "{bad}");
    }
}

#[test]
fn no_zwave_without_its_bridge() {
    let m = open(plug());
    assert!(m.describe().unwrap().devices.iter().all(|d| d.reference != "zwave"));
    assert!(m.act("zwave", "network.mesh", "scan", &State::new()).is_err() || published().iter().all(|(t, _)| !t.starts_with("zwave/")));
}

#[test]
fn the_zwave_network_of_another_installation_does_not_show() {
    testing::reset();
    brokers(vec![zwave(), plug()], false);
    let theirs: Mqtt = testing::open(json!({"host": "10.0.0.5"}), None);
    let home: Mqtt = testing::open(json!({"host": "192.168.1.30"}), None);
    theirs.describe().unwrap();
    let mine: Vec<String> = home.describe().unwrap().devices.into_iter().map(|d| d.reference).collect();
    assert_eq!(mine, vec!["prise_bureau"]);
    assert!(home.act("zwave", "network.mesh", "add", &params(json!({"code": ""}))).is_err());
    assert!(home.act("zwave_c0ffee01_2", "switch.relay", "set", &params(json!({"on": false}))).is_err());
}

#[test]
fn a_value_the_broker_kept_too_late_is_asked_again() {
    let switch = zwave().into_iter().find(|(t, _)| t.ends_with("binary_switch_current/config")).unwrap();
    let m = open(vec![("zwave/bridge/state", json!("online"))]);
    testing::check(&m, MANIFEST);
    let asked = || -> usize { testing::sent().iter().filter(|(_, d)| d[0] == 0x82 && filters(d).contains(&"zwave/nodes/2/binary_switch/current".to_string())).count() };
    m.on_message(1, &packet::publish(switch.0, &payload(&switch.1), true)).unwrap();
    assert_eq!(asked(), 1);
    // The beat: still nothing heard on it, so once more.
    m.on_message(2, &[]).unwrap();
    assert_eq!(asked(), 2);
    m.on_message(1, &packet::publish("zwave/nodes/2/binary_switch/current", br#"{"value": true}"#, true)).unwrap();
    assert_eq!(testing::check(&m, MANIFEST)["zwave_c0ffee01_2"]["on"], true);
    m.on_message(2, &[]).unwrap();
    assert_eq!(asked(), 2, "a topic heard is not asked again");
}
