use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
/// Five inverters behind one Datamanager (fixtures of pyfronius, MIT).
const INFO: &str = include_str!("../testdata/inverter-info.json");
const FLOW: &str = include_str!("../testdata/power-flow.json");

fn wrap(data: Value) -> Value {
    json!({"Body": {"Data": data}, "Head": {"Status": {"Code": 0, "Reason": "", "UserMessage": ""}}})
}

fn at(host_: &str, info: Value, flow: Value) {
    testing::answer_json("GET", &format!("http://{host_}/solar_api/v1/GetInverterInfo.cgi"), &info);
    testing::answer_json("GET", &format!("http://{host_}/solar_api/v1/GetPowerFlowRealtimeData.fcgi"), &flow);
    testing::answer_json("GET", &format!("http://{host_}/solar_api/GetAPIVersion.cgi"), &json!({"APIVersion": 1, "BaseURL": "/solar_api/v1/", "CompatibilityRange": "1.8-1"}));
}

/// A GEN24 with a battery, at midday.
fn gen24(host_: &str) {
    at(
        host_,
        wrap(json!({"1": {"CustomName": "Symo GEN24 &amp; BYD", "DT": 1, "PVPower": 10000, "Show": 1, "StatusCode": 7, "UniqueID": "33021"}})),
        wrap(json!({
            "Site": {"Mode": "bidirectional", "P_Grid": -1200.5, "P_Load": -1800.0, "P_Akku": -2000.0, "P_PV": 5000.5, "E_Day": null, "E_Total": 1234567.0, "Meter_Location": "grid"},
            "Inverters": {"1": {"DT": 1, "P": 3000.5, "SOC": 64.6, "Battery_Mode": "normal", "E_Day": 15320.0, "E_Total": 1234567.0}}
        })),
    );
}

fn source(host_: &str) -> Fronius {
    testing::open(json!({"host": host_}), None)
}

#[test]
fn names_are_decoded() {
    assert_eq!(decode("&#80;&#114;&#105;&#109;&#111;&#32;&#56;"), "Primo 8");
    assert_eq!(decode("A &amp; B &#x41; &bogus; tail&"), "A & B A &bogus; tail&");
}

#[test]
fn a_datamanager_with_five_inverters_at_night() {
    testing::reset();
    at("10.0.0.20", serde_json::from_str(INFO).unwrap(), serde_json::from_str(FLOW).unwrap());
    let f = source("10.0.0.20");
    let d = f.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("fronius-38183"));
    let names: Vec<(&str, &str)> = d.devices.iter().map(|x| (x.reference.as_str(), x.name.as_str())).collect();
    assert_eq!(
        names,
        [
            ("inverter:1", "Primo 8.2-1 ("),
            ("inverter:2", "Primo 5.0-1 20"),
            ("inverter:3", "Galvo 3.1-1 20"),
            ("inverter:55", "Galvo 3.0-1 (5"),
            ("inverter:240", "tr-3pn-01"),
            ("grid", "Fronius réseau")
        ]
    );
    let states = testing::check(&f, MANIFEST);
    // Asleep: no power; the site's counters belong to all of them, so to none.
    assert_eq!(states["inverter:1"]["power"], json!(0.0));
    assert_eq!(states["inverter:1"]["energy_today"], json!(0.0));
    assert!(states["inverter:1"].get("energy_total").is_none());
    assert_eq!(states["grid"]["power"], json!(367.722145));
    assert!(!states.contains_key("battery"));
    assert!(matches!(f.act("grid", "energy.power", "set", &State::new()), Err(Error::Unsupported(_))));
}

#[test]
fn a_gen24_with_its_battery() {
    testing::reset();
    gen24("10.0.0.21");
    let f = source("10.0.0.21");
    let states = testing::check(&f, MANIFEST);
    assert_eq!(states["inverter:1"]["power"], json!(3000.5));
    assert_eq!(states["inverter:1"]["energy_today"], json!(15.32));
    assert_eq!(states["inverter:1"]["energy_total"], json!(1234.57));
    assert_eq!(states["grid"]["power"], json!(-1200.5));
    assert_eq!(states["battery"]["soc"], json!(65));
    assert_eq!(states["battery"]["status"], json!("charging"));
    assert_eq!(states["battery"]["power"], json!(2000.0));
    // The names are read once.
    let before = testing::requests().iter().filter(|r| r.contains("GetInverterInfo")).count();
    f.read().unwrap();
    assert_eq!(testing::requests().iter().filter(|r| r.contains("GetInverterInfo")).count(), before);
}

#[test]
fn an_error_of_the_datamanager_and_a_bad_address() {
    testing::reset();
    testing::answer_json(
        "GET",
        "http://10.0.0.22/solar_api/v1/GetPowerFlowRealtimeData.fcgi",
        &json!({"Body": {"Data": {}}, "Head": {"Status": {"Code": 8, "Reason": "Transfer timeout"}}}),
    );
    assert!(matches!(source("10.0.0.22").read(), Err(Error::Unreachable(m)) if m.contains("Transfer timeout")));
    assert!(matches!(Fronius::open(json!({"host": "10.0.0.1/x?"}), None), Err(Error::Invalid(_))));
}

#[test]
fn found_on_the_network() {
    testing::reset();
    gen24("10.0.0.23");
    let found = Fronius::identify("10.0.0.23", None).unwrap();
    assert_eq!(found.model, "Fronius Symo GEN24 & BYD");
    assert_eq!(found.device_id.as_deref(), Some("33021"));
    assert!(Fronius::identify("10.0.0.99", None).is_none());
}

#[test]
fn two_installations_see_only_their_own_inverters() {
    testing::reset();
    gen24("10.0.0.24");
    at("10.0.0.25", serde_json::from_str(INFO).unwrap(), serde_json::from_str(FLOW).unwrap());
    let a = source("10.0.0.24").describe().unwrap();
    let b = source("10.0.0.25").describe().unwrap();
    assert_eq!(a.devices.iter().filter(|d| d.reference.starts_with("inverter:")).count(), 1);
    assert!(a.devices.iter().any(|d| d.reference == "battery"));
    assert!(b.devices.iter().all(|d| d.reference != "battery" && d.name != "Symo GEN24 & BYD"));
    assert_ne!(a.identity, b.identity);
}
