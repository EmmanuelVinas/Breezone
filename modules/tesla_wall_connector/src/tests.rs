use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// What a three-phase Wall Connector tells while charging (as the tesla-wall-connector library
/// documents it).
const VITALS: &str = r#"{"contactor_closed":true,"vehicle_connected":true,"session_s":3600,"grid_v":230.1,"grid_hz":49.928,"vehicle_current_a":16.1,"currentA_a":16.0,"currentB_a":16.1,"currentC_a":15.9,"currentN_a":0.0,"voltageA_v":230.0,"voltageB_v":231.0,"voltageC_v":229.0,"relay_coil_v":11.8,"pcba_temp_c":29.2,"handle_temp_c":25.3,"mcu_temp_c":35.1,"uptime_s":831580,"input_thermopile_uv":-233,"prox_v":0.0,"pilot_high_v":11.9,"pilot_low_v":-11.9,"session_energy_wh":11023.4,"config_status":5,"evse_state":11,"current_alerts":[]}"#;
const LIFETIME: &str = r#"{"contactor_cycles":91,"contactor_cycles_loaded":0,"alert_count":15,"thermal_foldbacks":0,"avg_startup_temp":nan,"charge_starts":91,"energy_wh":159720,"connector_cycles":45,"uptime_s":2134124,"charging_time_s":43206}"#;

fn at(host_: &str, serial: &str) {
    testing::answer("GET", &format!("http://{host_}/api/1/vitals"), 200, VITALS);
    testing::answer("GET", &format!("http://{host_}/api/1/lifetime"), 200, LIFETIME);
    testing::answer(
        "GET",
        &format!("http://{host_}/api/1/version"),
        200,
        format!(r#"{{"firmware_version":"24.36.3+gd8bf3fb5e04a19","part_number":"1529455-02-D","serial_number":"{serial}","web_service":"0.1.2"}}"#),
    );
}

fn source(host_: &str) -> WallConnector {
    testing::open(json!({"host": host_}), None)
}

#[test]
fn a_car_charging_on_three_phases() {
    testing::reset();
    at("10.0.0.60", "PGT21100000A");
    let w = source("10.0.0.60");
    let d = w.describe().unwrap();
    assert_eq!((d.identity.as_deref(), d.firmware.as_deref()), (Some("twc-pgt21100000a"), Some("24.36.3+gd8bf3fb5e04a19")));
    let states = testing::check(&w, MANIFEST);
    assert_eq!(states["charger"]["power"], json!(11040.2));
    assert_eq!(states["charger"]["power_b"], json!(3719.1));
    assert_eq!(states["charger"]["energy_in"], json!(159.72));
    assert_eq!(states["status"]["text"], json!("En charge"));
    assert_eq!(states["vehicle"]["code"], json!("yes"));
    assert_eq!(states["session"]["value"], json!(11.023));
    assert!(matches!(w.act("charger", "energy.power", "set", &State::new()), Err(Error::Unsupported(_))));
}

#[test]
fn a_lifetime_counter_that_does_not_answer_keeps_its_last_value() {
    testing::reset();
    at("10.0.0.61", "A");
    let w = source("10.0.0.61");
    testing::answer("GET", "http://10.0.0.61/api/1/lifetime", 500, "");
    let states = w.read().unwrap();
    assert!(states.iter().all(|(r, _)| r != "charger"), "not told before the counter answered");
    testing::answer("GET", "http://10.0.0.61/api/1/lifetime", 200, LIFETIME);
    w.read().unwrap();
    testing::answer("GET", "http://10.0.0.61/api/1/lifetime", 500, "");
    let states = w.read().unwrap();
    assert_eq!(states.iter().find(|(r, _)| r == "charger").unwrap().1["energy_in"], json!(159.72));
}

#[test]
fn found_on_the_network() {
    testing::reset();
    at("10.0.0.62", "PGT2");
    let found = WallConnector::identify("10.0.0.62", None).unwrap();
    assert_eq!(found.device_id.as_deref(), Some("pgt2"));
    assert!(WallConnector::identify("10.0.0.99", None).is_none());
    assert_eq!(status(1), "Pas de véhicule");
    assert!(matches!(WallConnector::open(json!({"host": ""}), None), Err(Error::Invalid(_))));
}

#[test]
fn two_installations_see_only_their_own_charger() {
    testing::reset();
    at("10.0.0.63", "AAA");
    testing::answer(
        "GET",
        "http://10.0.0.64/api/1/vitals",
        200,
        VITALS.replace("\"evse_state\":11", "\"evse_state\":1").replace("\"vehicle_connected\":true", "\"vehicle_connected\":false"),
    );
    testing::answer("GET", "http://10.0.0.64/api/1/lifetime", 200, LIFETIME.replace("159720", "1000"));
    testing::answer("GET", "http://10.0.0.64/api/1/version", 200, r#"{"part_number":"x","serial_number":"BBB"}"#);
    let a = testing::check(&source("10.0.0.63"), MANIFEST);
    let b = testing::check(&source("10.0.0.64"), MANIFEST);
    assert_eq!((a["status"]["text"].clone(), b["status"]["text"].clone()), (json!("En charge"), json!("Pas de véhicule")));
    assert_eq!((a["charger"]["energy_in"].clone(), b["charger"]["energy_in"].clone()), (json!(159.72), json!(1.0)));
    assert_ne!(source("10.0.0.63").describe().unwrap().identity, source("10.0.0.64").describe().unwrap().identity);
}
