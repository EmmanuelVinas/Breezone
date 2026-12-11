use super::*;
use breezone_module_sdk::testing;

/// A GW1100's answer, as Cumulus MX gives it.
fn live() -> Value {
    serde_json::from_str(r#"{"common_list": [{"id": "0x02", "val": "23.5", "unit": "C"}, {"id": "0x07", "val": "57%"}, {"id": "3", "val": "23.5", "unit": "C"}, {"id": "0x03", "val": "14.5", "unit": "C"}, {"id": "0x0B", "val": "9.00 km/h"}, {"id": "0x0C", "val": "9.00 km/h"}, {"id": "0x19", "val": "26.64 km/h"}, {"id": "0x15", "val": "646.57 W/m2"}, {"id": "0x17", "val": "3"}, {"id": "0x0A", "val": "295"}], "rain": [{"id": "0x0D", "val": "0.0 mm"}, {"id": "0x0E", "val": "0.0 mm/Hr"}, {"id": "0x10", "val": "0.0 mm"}, {"id": "0x11", "val": "5.0 mm"}, {"id": "0x12", "val": "27.1 mm"}, {"id": "0x13", "val": "681.4 mm", "battery": "0"}], "piezoRain": [{"id": "0x0D", "val": "0.0 mm"}, {"id": "0x0E", "val": "1.2 mm/Hr"}, {"id": "0x10", "val": "3.4 mm"}, {"id": "0x11", "val": "10.7 mm"}, {"id": "0x12", "val": "32.3 mm"}, {"id": "0x13", "val": "678.3 mm", "battery": "5"}], "wh25": [{"intemp": "26.0", "unit": "C", "inhumi": "56%", "abs": "993.0 hPa", "rel": "1027.4 hPa", "battery": "0"}], "lightning": [{"distance": "12 km", "timestamp": "07/15/2024 20: 46: 42", "count": "0", "battery": "3"}], "co2": [{"temp": "24.4", "unit": "C", "humidity": "62%", "PM25": "0.9", "PM25_RealAQI": "4", "PM25_24HAQI": "7", "PM10": "0.9", "PM10_RealAQI": "1", "PM10_24HAQI": "2", "CO2": "323", "CO2_24H": "348", "battery": "6"}], "ch_pm25": [{"channel": "1", "PM25": "6.0", "PM25_RealAQI": "25", "PM25_24HAQI": "24", "battery": "5"}], "ch_leak": [{"channel": "2", "name": "", "battery": "4", "status": "Normal"}], "ch_aisle": [{"channel": "1", "name": "Chambre", "battery": "0", "temp": "24.9", "unit": "C", "humidity": "61%"}, {"channel": "5", "name": "", "battery": "0", "temp": "-14.4", "unit": "C", "humidity": "None"}], "ch_soil": [{"channel": "1", "name": "", "battery": "5", "humidity": "56%"}], "ch_temp": [{"channel": "1", "name": "", "temp": "21.5", "unit": "C", "battery": "3"}], "ch_leaf": [{"channel": "1", "name": "CH1 Leaf Wetness", "humidity": "10%", "battery": "5"}],"debug":[{"heap":"73268","runtime":"335901","usr_interval":"19","is_cnip":false}]}"#).unwrap()
}

fn gateway(ip: &str, mac: &str, live: &Value) {
    testing::answer_json("GET", &format!("http://{ip}/get_version"), &json!({"version": "Version: GW1100A_V2.3.4", "newVersion": "0", "platform": "ecowitt"}));
    testing::answer_json("GET", &format!("http://{ip}/get_network_info"), &json!({"mac": mac, "ehtIpType": "1"}));
    testing::answer_json("GET", &format!("http://{ip}/get_livedata_info"), live);
}

fn open(host: &str, mac: Option<&str>) -> Ecowitt {
    Ecowitt::open(json!({"host": host, "device_id": mac}), None).unwrap()
}

fn get(states: &[(String, State)], r: &str) -> Value {
    Value::Object(states.iter().find(|(x, _)| x == r).unwrap_or_else(|| panic!("{r}")).1.clone())
}

#[test]
fn units_turned_metric() {
    assert_eq!(metric("73.4", Some("F")), Some((23.0, "°C")));
    assert_eq!(metric("29.92 inHg", None), Some((1013.2, "hPa")));
    assert_eq!(metric("10.0 mph", None), Some((16.1, "km/h")));
    assert_eq!(metric("2.5 m/s", None), Some((9.0, "km/h")));
    assert_eq!(metric("0.10 in/Hr", None), Some((2.5, "mm/h")));
    assert_eq!(metric("57%", None), Some((57.0, "%")));
    assert_eq!(metric("-14.4", Some("C")), Some((-14.4, "°C")));
    assert_eq!(metric("None", None), None);
    assert_eq!(version(&json!({"version": "Version: GW2000A_V3.1.4"})), Some(("GW2000A".into(), "V3.1.4".into())));
}

#[test]
fn a_station_and_its_sensors() {
    testing::reset();
    gateway("10.0.0.70", "E8:DB:84:0F:15:43", &live());
    let e = open("10.0.0.70", None);
    let d = e.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref(), d.identity.as_deref()), ("Ecowitt GW1100A", Some("V2.3.4"), Some("ecowitt-e8db840f1543")));
    let names: Vec<String> = d.devices.iter().map(|d| format!("{}={}", d.reference, d.name)).collect();
    for n in [
        "outdoor=Ecowitt – extérieur",
        "indoor=Ecowitt – intérieur",
        "wind=Ecowitt – vent",
        "rain_rate=Ecowitt – pluie (intensité)",
        "aisle_1=Ecowitt – Chambre",
        "aisle_5=Ecowitt – capteur 5",
        "soil_1=Ecowitt – humidité du sol 1",
        "leaf_1=Ecowitt – CH1 Leaf Wetness",
        "leak_2=Ecowitt – fuite 2",
        "co2=Ecowitt – qualité de l'air",
        "lightning=Ecowitt – distance de la foudre",
    ] {
        assert!(names.contains(&n.to_string()), "{n} in {names:?}");
    }
    let r = e.read().unwrap();
    assert_eq!(get(&r, "outdoor"), json!({"temperature": 23.5, "humidity": 57.0}));
    assert_eq!(get(&r, "indoor"), json!({"temperature": 26.0, "humidity": 56.0, "pressure": 1027.4}));
    assert_eq!(get(&r, "wind"), json!({"value": 9.0, "unit": "km/h"}));
    assert_eq!(get(&r, "wind_direction"), json!({"value": 295.0, "unit": "°"}));
    assert_eq!(get(&r, "uv"), json!({"value": 3.0, "unit": ""}));
    assert_eq!(get(&r, "rain_rate"), json!({"value": 1.2, "unit": "mm/h"}), "the piezo gauge first");
    assert_eq!(get(&r, "rain_day"), json!({"value": 3.4, "unit": "mm"}));
    assert_eq!(get(&r, "aisle_5"), json!({"temperature": -14.4}), "no humidity on that one");
    assert_eq!(get(&r, "leak_2"), json!({"leak": false, "battery": 80.0}));
    assert_eq!(get(&r, "co2"), json!({"co2": 323.0, "temperature": 24.4, "humidity": 62.0}), "6 is not a level of 0 to 5");
    assert_eq!(get(&r, "pm25_1"), json!({"value": 6.0, "unit": "µg/m³"}));
    assert_eq!(get(&r, "lightning"), json!({"value": 12.0, "unit": "km"}));
    assert!(e.act("wind", "generic.sensor", "set", &State::new()).is_err());
}

#[test]
fn imperial_units_and_a_leak() {
    testing::reset();
    let v = json!({
        "common_list": [{"id": "0x02", "val": "73.4", "unit": "F"}, {"id": "0x0B", "val": "10.0 mph"}],
        "rain": [{"id": "0x10", "val": "0.50 in"}],
        "wh25": [{"intemp": "68.0", "unit": "F", "inhumi": "40%", "rel": "29.92 inHg"}],
        "ch_leak": [{"channel": "1", "name": "Lave-linge", "battery": "5", "status": "Leak"}]
    });
    gateway("10.0.0.71", "E8:DB:84:00:00:01", &v);
    let r = open("10.0.0.71", None).read().unwrap();
    assert_eq!(get(&r, "outdoor"), json!({"temperature": 23.0}));
    assert_eq!(get(&r, "wind"), json!({"value": 16.1, "unit": "km/h"}));
    assert_eq!(get(&r, "rain_day"), json!({"value": 12.7, "unit": "mm"}));
    assert_eq!(get(&r, "indoor"), json!({"temperature": 20.0, "humidity": 40.0, "pressure": 1013.2}));
    assert_eq!(get(&r, "leak_1"), json!({"leak": true, "battery": 100.0}));
}

#[test]
fn found_by_the_network_search() {
    testing::reset();
    gateway("10.0.0.70", "E8:DB:84:0F:15:43", &live());
    let f = Ecowitt::identify("10.0.0.70", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref(), f.firmware.as_deref()), ("Ecowitt GW1100A", Some("e8db840f1543"), Some("V2.3.4")));
    testing::answer_json("GET", "http://10.0.0.72/get_version", &json!({"version": "1.2"}));
    assert!(Ecowitt::identify("10.0.0.72", None).is_none());
}

/// Two homes, each with its gateway at the same address on its own network: a source refuses the
/// other's gateway and never shows its sensors.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    gateway("10.0.0.70", "E8:DB:84:0F:15:43", &live());
    let mine = open("10.0.0.70", Some("E8:DB:84:0F:15:43"));
    assert!(mine.read().is_ok());
    let theirs = json!({"ch_aisle": [{"channel": "3", "name": "Bureau d'à côté", "temp": "19.0", "unit": "C", "humidity": "50%"}]});
    gateway("10.0.0.70", "E8:DB:84:99:99:99", &theirs);
    let mine = open("10.0.0.70", Some("e8db840f1543"));
    assert!(matches!(mine.describe(), Err(Error::Unreachable(e)) if e.contains("address changed")));
    assert!(matches!(mine.read(), Err(Error::Unreachable(_))));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
}
