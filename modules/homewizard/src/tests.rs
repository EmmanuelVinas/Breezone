use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// What a P1 meter of the Netherlands tells (fixture of python-homewizard-energy).
const P1: &str = r#"{ "wifi_ssid": "My Wi-Fi", "wifi_strength": 100, "smr_version": 50, "meter_model": "ISKRA 2M550T-101", "unique_id": "4E47475955", "active_tariff": 2, "total_power_import_kwh": 13779.338, "total_power_import_t1_kwh": 10830.511, "total_power_import_t2_kwh": 2948.827, "total_power_export_kwh": 0, "total_power_export_t1_kwh": 0, "total_power_export_t2_kwh": 0, "active_power_w": -543, "active_power_l1_w": -676, "active_power_l2_w": 133, "active_power_l3_w": 0, "active_current_l1_a": -4, "active_current_l2_a": 2, "active_current_l3_a": 0, "active_frequency_hz": 50, "voltage_sag_l1_count": 1, "voltage_sag_l2_count": 1, "voltage_sag_l3_count": 0, "voltage_swell_l1_count": 0, "voltage_swell_l2_count": 0, "voltage_swell_l3_count": 0, "any_power_fail_count": 4, "long_power_fail_count": 5, "total_gas_m3": 2569.646, "gas_timestamp": 210606140010, "gas_unique_id": "4E474C5944", "active_power_average_w": 123.000, "montly_power_peak_w": 1111.000, "montly_power_peak_timestamp": 230101080010, "external": [ { "unique_id": "4E474C5944", "type": "gas_meter", "timestamp": 210606140010, "value": 111.111, "unit": "m3" }, { "unique_id": "4E475241414459", "type": "heat_meter", "timestamp": 210606140010, "value": 222.222, "unit": "m3" }, { "unique_id": "4E474D5943", "type": "warm_water_meter", "timestamp": 210606140010, "value": 333.333, "unit": "m3" }, { "unique_id": "4E475347", "type": "water_meter", "timestamp": 210606140010, "value": 444.444, "unit": "m3" }, { "unique_id": "4E4754414C414859", "type": "inlet_heat_meter", "timestamp": 210606140010, "value": 555.555, "unit": "m3" } ]}"#;
/// A three-phase kWh meter.
const KWH3: &str = r#"{ "wifi_ssid": "HW WiFi", "wifi_strength": 84, "total_power_import_kwh": 2940.101, "total_power_import_t1_kwh": 2940.101, "total_power_export_kwh": 0, "total_power_export_t1_kwh": 0, "active_power_w": 7100.278, "active_power_l1_w": 0, "active_power_l2_w": 3547.015, "active_power_l3_w": 3553.263, "active_voltage_l1_v": 230.751, "active_voltage_l2_v": 228.391, "active_voltage_l3_v": 229.612, "active_current_a": 30.999, "active_current_l1_a": 0, "active_current_l2_a": 15.521, "active_current_l3_a": 15.477, "active_apparent_current_a": 31.058, "active_apparent_current_l1_a": 0, "active_apparent_current_l2_a": 15.539, "active_apparent_current_l3_a": 15.519, "active_reactive_current_a": 1.872, "active_reactive_current_l1_a": 0, "active_reactive_current_l2_a": 0.73, "active_reactive_current_l3_a": 1.143, "active_apparent_power_va": 7112.293, "active_apparent_power_l1_va": 0, "active_apparent_power_l2_va": 3548.879, "active_apparent_power_l3_va": 3563.414, "active_reactive_power_var": -429.025, "active_reactive_power_l1_var": 0, "active_reactive_power_l2_var": -166.675, "active_reactive_power_l3_var": -262.35, "active_power_factor_l1": 1, "active_power_factor_l2": 0.999, "active_power_factor_l3": 0.997, "active_frequency_hz": 49.926}"#;

fn device_json(product: &str, serial: &str) -> Value {
    json!({"product_type": product, "product_name": "x", "serial": serial, "firmware_version": "2.11", "api_version": "v1"})
}

fn at(host_: &str, product: &str, serial: &str, data: &str) {
    // The last answer given wins among those whose address matches: `/api` first.
    testing::answer_json("GET", &format!("http://{host_}/api"), &device_json(product, serial));
    testing::answer_json("GET", &format!("http://{host_}/api/v1/data"), &serde_json::from_str(data).unwrap());
}

fn source(host_: &str) -> HomeWizard {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn a_p1_meter_with_gas_and_other_meters() {
    testing::reset();
    at("10.0.0.10", "HWE-P1", "3C39E7AABBCC", P1);
    let h = source("10.0.0.10");
    let d = h.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("homewizard-3c39e7aabbcc"));
    let refs: Vec<&str> = d.devices.iter().map(|x| x.reference.as_str()).collect();
    assert_eq!(refs, ["meter", "gas", "external/4E475241414459", "external/4E474D5943", "external/4E475347", "external/4E4754414C414859"]);
    let states = testing::check(&h, MANIFEST);
    assert_eq!(states["meter"], params(json!({"power": -543.0, "power_a": -676.0, "power_b": 133.0, "power_c": 0.0, "energy_in": 13779.338, "energy_out": 0.0})));
    assert_eq!(states["gas"], params(json!({"value": 2569.646, "unit": "m³"})));
    assert_eq!(states["external/4E475347"], params(json!({"value": 444.444, "unit": "m³"})));
    // A meter only tells.
    assert!(matches!(h.act("meter", "switch.relay", "set", &params(json!({"on": true}))), Err(Error::Unsupported(_))));
}

#[test]
fn a_three_phase_kwh_meter_and_a_water_meter() {
    testing::reset();
    at("10.0.0.11", "HWE-KWH3", "aa", KWH3);
    at("10.0.0.12", "HWE-WTR", "bb", r#"{"wifi_ssid":"x","wifi_strength":100,"active_liter_lpm":13.12,"total_liter_m3":8129.123}"#);
    let states = testing::check(&source("10.0.0.11"), MANIFEST);
    assert_eq!(states["meter"]["power"], json!(7100.278));
    assert_eq!(states["meter"]["power_b"], json!(3547.015));
    assert_eq!(states["meter"]["voltage"], json!(230.751));
    assert_eq!(states["meter"]["current"], json!(30.999));
    assert_eq!(states["meter"]["energy_in"], json!(2940.101));
    let states = testing::check(&source("10.0.0.12"), MANIFEST);
    assert_eq!(states["water"], params(json!({"value": 8129.123, "unit": "m³"})));
    assert_eq!(states["flow"], params(json!({"value": 13.12, "unit": "L/min"})));
}

#[test]
fn an_energy_socket() {
    testing::reset();
    at(
        "10.0.0.13",
        "HWE-SKT",
        "cc",
        r#"{"wifi_ssid":"x","wifi_strength":100,"total_power_import_t1_kwh":10830.511,"total_power_export_t1_kwh":2948.827,"active_power_w":123,"active_power_l1_w":123}"#,
    );
    testing::answer_json("GET", "http://10.0.0.13/api/v1/state", &json!({"power_on": true, "switch_lock": false, "brightness": 255}));
    testing::answer("PUT", "http://10.0.0.13/api/v1/state", 200, b"{\"power_on\":false}".to_vec());
    let h = source("10.0.0.13");
    assert_eq!(h.describe().unwrap().devices[0].traits, ["switch.relay@1", "energy.power@1", "energy.meter@1"]);
    let states = testing::check(&h, MANIFEST);
    assert_eq!(states["meter"], params(json!({"on": true, "power": 123.0, "energy_in": 10830.511, "energy_out": 2948.827})));
    h.act("meter", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert!(testing::requests().contains(&"PUT http://10.0.0.13/api/v1/state".to_string()), "{:?}", testing::requests());
    // Locked on in the app: Breezone does not switch it.
    testing::answer_json("GET", "http://10.0.0.13/api/v1/state", &json!({"power_on": true, "switch_lock": true}));
    assert!(matches!(h.act("meter", "switch.relay", "set", &params(json!({"on": false}))), Err(Error::Unsupported(m)) if m.contains("locked")));
}

#[test]
fn the_local_api_off_or_another_device() {
    testing::reset();
    testing::answer_json("GET", "http://10.0.0.14/api", &device_json("HWE-P1", "dd"));
    testing::answer("GET", "http://10.0.0.14/api/v1/data", 403, b"{\"error\":{\"id\":202,\"description\":\"API disabled\"}}".to_vec());
    assert!(matches!(source("10.0.0.14").read(), Err(Error::Invalid(m)) if m.contains("Local API")));
    let moved: HomeWizard = testing::open(json!({"host": "10.0.0.14", "device_id": "ee"}), None);
    assert!(matches!(moved.describe(), Err(Error::Unreachable(m)) if m.contains("another")));
    assert!(HomeWizard::open(json!({"host": "a b"}), None).is_err());
}

#[test]
fn found_on_the_network() {
    testing::reset();
    let f = HomeWizard::identify("10.0.0.15", Some(&json!({"txt": {"product_type": "HWE-P1", "serial": "3C39E7AABBCC", "api_enabled": "1"}}))).unwrap();
    assert_eq!(f.model, "HomeWizard P1");
    assert_eq!(f.device_id.as_deref(), Some("3c39e7aabbcc"));
    testing::answer_json("GET", "http://10.0.0.16/api", &device_json("HWE-SKT", "FF"));
    let f = HomeWizard::identify("10.0.0.16", None).unwrap();
    assert_eq!(f.model, "HomeWizard Energy Socket");
    assert!(HomeWizard::identify("10.0.0.17", None).is_none());
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    at("10.0.1.10", "HWE-P1", "mine", P1);
    at("10.0.2.10", "HWE-KWH3", "theirs", KWH3);
    let mine = source("10.0.1.10");
    assert_eq!(mine.describe().unwrap().identity.as_deref(), Some("homewizard-mine"));
    mine.read().unwrap();
    assert!(testing::requests().iter().all(|r| r.contains("10.0.1.10")), "{:?}", testing::requests());
}
