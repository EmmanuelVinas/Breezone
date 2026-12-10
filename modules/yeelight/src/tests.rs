use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// The answer of a light to `get_prop`, after a notification it sent unasked.
fn answer_props(id: u64, values: &[&str]) -> Vec<u8> {
    let notify = json!({"method": "props", "params": {"power": "on"}}).to_string();
    format!("{notify}\r\n{}\r\n", json!({"id": id, "result": values})).into_bytes()
}

fn source(at: &str) -> Yeelight {
    testing::open(json!({"host": at}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn sent() -> Vec<Value> {
    testing::exchanged().into_iter().map(|(_, b)| serde_json::from_slice(&b).unwrap()).collect()
}

const COLOR_BULB: &[&str] = &["on", "80", "4000", "16711680", "1", "Salon", "", "", "", "", ""];

#[test]
fn a_colour_bulb() {
    testing::reset();
    testing::queue_exchanges((1..=5).map(|id| answer_props(id, COLOR_BULB)).collect());
    let y = source("10.0.0.40");
    let d = y.describe().unwrap();
    assert_eq!(d.devices.len(), 1);
    assert_eq!(d.devices[0].name, "Salon");
    let states = testing::check(&y, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 80, "color": "#ff0000", "mode": "color", "color_temp_min": 1700, "color_temp_max": 6500})));
}

#[test]
fn a_ceiling_light_with_its_ambient_light() {
    testing::reset();
    let ceiling = ["off", "50", "3000", "", "2", "Chambre", "on", "30", "", "65280", "1"];
    testing::queue_exchanges((1..=5).map(|id| answer_props(id, &ceiling)).collect());
    let y = source("10.0.0.41");
    let refs: Vec<String> = y.describe().unwrap().devices.into_iter().map(|d| d.reference).collect();
    assert_eq!(refs, ["light", "ambient"]);
    let states = testing::check(&y, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": false, "brightness": 50, "color_temp": 3000, "mode": "white", "color_temp_min": 2700, "color_temp_max": 6500})));
    assert_eq!(states["ambient"]["color"], json!("#00ff00"));
}

#[test]
fn orders() {
    testing::reset();
    let ok = |id: u64| format!("{}\r\n", json!({"id": id, "result": ["ok"]})).into_bytes();
    testing::queue_exchanges((1..=7).map(ok).collect());
    let y = source("10.0.0.42");
    y.act("light", "light", "set", &params(json!({"color": "#00ff80", "brightness": 40}))).unwrap();
    y.act("light", "light", "set", &params(json!({"brightness": 0}))).unwrap();
    y.act("ambient", "light", "set", &params(json!({"color_temp": 9000}))).unwrap();
    y.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    let calls: Vec<(String, Value)> = sent().into_iter().map(|v| (v["method"].as_str().unwrap().to_string(), v["params"].clone())).collect();
    assert_eq!(
        calls,
        vec![
            ("set_power".into(), json!(["on", "smooth", 300])),
            ("set_rgb".into(), json!([0x00ff80, "smooth", 300])),
            ("set_bright".into(), json!([40, "smooth", 300])),
            ("set_power".into(), json!(["off", "smooth", 300])),
            ("bg_set_power".into(), json!(["on", "smooth", 300])),
            ("bg_set_ct_abx".into(), json!([6500, "smooth", 300])),
            ("set_power".into(), json!(["off", "smooth", 300])),
        ]
    );
    assert!(testing::changed_count() >= 4);
}

#[test]
fn lan_control_off() {
    testing::reset();
    testing::queue_exchanges(vec![vec![]]);
    assert!(matches!(source("10.0.0.43").read(), Err(Error::Unreachable(m)) if m.contains("LAN Control")));
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    testing::queue_exchanges((1..=5).map(|id| answer_props(id, COLOR_BULB)).collect());
    let mine = source("10.0.1.40");
    assert_eq!(mine.describe().unwrap().identity.as_deref(), Some("yeelight-10.0.1.40"));
    mine.read().unwrap();
    assert!(testing::exchanged().iter().all(|(url, _)| url == "tcp://10.0.1.40:55443"), "{:?}", testing::requests());
}
