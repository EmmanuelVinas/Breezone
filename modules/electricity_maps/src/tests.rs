use super::*;
use breezone_module_sdk::testing;
use breezone_module_sdk::{host::Answer, Header};

const MANIFEST: &str = include_str!("../manifest.json");

fn intensity(zone: &str, value: f64) -> Value {
    json!({"zone": zone, "carbonIntensity": value, "datetime": "2026-12-10T14:00:00.000Z", "updatedAt": "2026-12-10T14:41:00.000Z", "isEstimated": true, "estimationMethod": "TIME_SLICER_AVERAGE"})
}

fn breakdown(zone: &str, fossil_free: f64, renewable: f64) -> Value {
    json!({"zone": zone, "fossilFreePercentage": fossil_free, "renewablePercentage": renewable, "powerConsumptionTotal": 52000})
}

fn open(config: Value) -> ElectricityMaps {
    testing::open(config, Some(json!({"api_key": "key-a"})))
}

#[test]
fn the_intensity_and_the_shares_of_a_zone() {
    testing::reset();
    testing::set_now(1_800_000_000);
    testing::answer_json("GET", "/carbon-intensity/latest", &intensity("FR", 31.4));
    testing::answer_json("GET", "/power-breakdown/latest", &breakdown("FR", 96.0, 27.55));
    let em = open(json!({"zone": "fr", "latitude": 43.6, "longitude": 1.44}));
    let states = testing::check(&em, MANIFEST);
    assert_eq!(states[INTENSITY]["value"], json!(31.4));
    assert_eq!(states[INTENSITY]["unit"], json!("gCO₂eq/kWh"));
    assert_eq!((states[FOSSIL_FREE]["value"].clone(), states[RENEWABLE]["value"].clone()), (json!(96.0), json!(27.6)));
    assert_eq!(em.describe().unwrap().model, "Electricity Maps (FR)");
    let asked = testing::requests();
    assert!(asked.iter().all(|r| r.contains("?zone=FR")), "the zone wins over the place: {asked:?}");
}

#[test]
fn the_place_of_the_home_without_a_zone() {
    testing::reset();
    testing::answer_json("GET", "/carbon-intensity/latest", &intensity("FR", 40.0));
    testing::answer_json("GET", "/power-breakdown/latest", &breakdown("FR", 95.0, 30.0));
    let em = open(json!({"latitude": 43.6, "longitude": 1.44}));
    em.read().unwrap();
    assert!(testing::requests()[0].ends_with("/v3/carbon-intensity/latest?lat=43.6&lon=1.44"), "{:?}", testing::requests());
    assert!(ElectricityMaps::open(json!({"zone": "FR"}), None).is_err(), "no key");
    assert!(ElectricityMaps::open(json!({}), Some(json!({"api_key": "k"}))).is_err(), "no zone, no place");
    assert!(ElectricityMaps::open(json!({"zone": "FR&x=1"}), Some(json!({"api_key": "k"}))).is_err());
}

/// Asked every 15 minutes, not at each reading nor after a restart.
#[test]
fn asked_again_only_when_old() {
    testing::reset();
    testing::set_now(1_800_000_000);
    testing::answer_json("GET", "/carbon-intensity/latest", &intensity("FR", 31.0));
    testing::answer_json("GET", "/power-breakdown/latest", &breakdown("FR", 96.0, 27.0));
    let em = open(json!({"zone": "FR"}));
    em.read().unwrap();
    em.read().unwrap();
    let restarted = open(json!({"zone": "FR"}));
    restarted.read().unwrap();
    assert_eq!(testing::requests().len(), 2, "{:?}", testing::requests());
    testing::set_now(1_800_000_000 + ASK_EVERY);
    testing::answer_json("GET", "/carbon-intensity/latest", &intensity("FR", 55.0));
    assert_eq!(restarted.read().unwrap()[0].1["value"], json!(55.0));
    assert_eq!(testing::requests().len(), 4);
}

/// Too many requests: not asked again before the time the service says; the figures kept hold
/// meanwhile, then the source is unavailable once they are stale.
#[test]
fn a_refusal_is_not_asked_again_before_its_time() {
    testing::reset();
    let t0 = 1_800_000_000;
    testing::set_now(t0);
    testing::answer_json("GET", "/carbon-intensity/latest", &intensity("FR", 31.0));
    testing::answer_json("GET", "/power-breakdown/latest", &breakdown("FR", 96.0, 27.0));
    let em = open(json!({"zone": "FR"}));
    em.read().unwrap();
    testing::respond("GET", "/carbon-intensity/latest", |_, _| Answer {
        status: 429,
        headers: vec![Header { name: "Retry-After".into(), value: "7200".into() }],
        body: br#"{"error": "Too Many Requests"}"#.to_vec(),
    });
    testing::set_now(t0 + ASK_EVERY);
    assert_eq!(em.read().unwrap()[0].1["value"], json!(31.0), "the last figures hold");
    testing::set_now(t0 + ASK_EVERY + 600);
    em.read().unwrap();
    assert_eq!(testing::requests().len(), 3, "not asked again before its time: {:?}", testing::requests());
    testing::set_now(t0 + STALE + 1);
    assert!(em.read().is_err(), "stale: unavailable");
}

#[test]
fn a_key_without_the_breakdown_keeps_the_intensity() {
    testing::reset();
    testing::set_now(1_800_000_000);
    testing::answer_json("GET", "/carbon-intensity/latest", &intensity("FR", 31.0));
    testing::answer("GET", "/power-breakdown/latest", 403, br#"{"status": "error", "code": "not_licensed", "message": "Not part of your plan"}"#.to_vec());
    let em = open(json!({"zone": "FR"}));
    let states = testing::check(&em, MANIFEST);
    assert_eq!(states.len(), 1, "the intensity alone: {states:?}");
    assert_eq!(em.describe().unwrap().devices.len(), 1);
    testing::set_now(1_800_000_000 + ASK_EVERY);
    em.read().unwrap();
    assert_eq!(testing::requests().iter().filter(|r| r.contains("power-breakdown")).count(), 1, "not asked again today");
}

#[test]
fn a_wrong_key_or_zone_is_told() {
    testing::reset();
    testing::answer("GET", "/carbon-intensity/latest", 401, br#"{"error": "Invalid auth-token"}"#.to_vec());
    let err = open(json!({"zone": "FR"})).read().unwrap_err();
    assert!(matches!(&err, Error::Invalid(m) if m.contains("API key")), "{err:?}");
    testing::reset();
    testing::answer("GET", "/carbon-intensity/latest", 404, br#"{"status": "error", "code": "zone_not_found", "message": "Zone 'XX' does not exist"}"#.to_vec());
    let err = open(json!({"zone": "XX"})).read().unwrap_err();
    assert!(matches!(&err, Error::Invalid(m) if m.contains("zone") && m.contains("XX")), "{err:?}");
    testing::reset();
    testing::answer("GET", "/carbon-intensity/latest", 502, b"<html>Bad gateway</html>".to_vec());
    assert!(matches!(open(json!({"zone": "FR"})).read(), Err(Error::Unreachable(_))));
    assert!(open(json!({"zone": "FR"})).act(INTENSITY, "generic.sensor", "set", &Map::new()).is_err());
}

/// Two installations, each with its own key and zone: each asks with its key only, reads its
/// zone only, and keeps nothing of the other's (store, diagnostic).
#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    testing::set_now(1_800_000_000);
    testing::respond("GET", "/carbon-intensity/latest", |headers, _| {
        let key = headers.iter().find(|(k, _)| *k == "auth-token").map(|(_, v)| v.to_string()).unwrap_or_default();
        let body = match key.as_str() {
            "key-a" => intensity("FR", 31.0),
            "key-b" => intensity("DE", 380.0),
            _ => json!({"error": "Invalid auth-token"}),
        };
        Answer { status: if key.is_empty() { 401 } else { 200 }, headers: vec![], body: body.to_string().into_bytes() }
    });
    testing::answer_json("GET", "/power-breakdown/latest", &breakdown("FR", 96.0, 27.0));
    let a = open(json!({"zone": "FR"}));
    assert_eq!(a.read().unwrap()[0].1["value"], json!(31.0));
    let store_a = testing::swap_store(Default::default());
    let b: ElectricityMaps = testing::open(json!({"zone": "DE"}), Some(json!({"api_key": "key-b"})));
    assert_eq!(b.read().unwrap()[0].1["value"], json!(380.0));
    let diagnostic = b.diagnostic().unwrap().to_string();
    assert!(!diagnostic.contains("FR") && !diagnostic.contains("key-"), "nothing of the other one, no key: {diagnostic}");
    let store_b = testing::swap_store(store_a);
    assert!(store_b.values().all(|v| !String::from_utf8_lossy(v).contains("\"FR\"")));
    assert_eq!(a.read().unwrap()[0].1["value"], json!(31.0), "A still reads its own zone");
    assert!(testing::requests().iter().filter(|r| r.contains("zone=DE")).count() >= 1);
    assert!(!a.diagnostic().unwrap().to_string().contains("DE"));
}
