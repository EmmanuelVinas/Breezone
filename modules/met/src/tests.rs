use super::*;
use breezone_module_sdk::testing;

/// 2026-12-10 00:00 UTC.
const MIDNIGHT: i64 = 1_796_860_800;

fn iso(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0).unwrap().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// A forecast as Met.no gives it: hourly steps from midnight UTC for two days.
fn sample(base: f64) -> Value {
    let series: Vec<Value> = (0..48)
        .map(|h| {
            let ts = MIDNIGHT + h * 3600;
            json!({
                "time": iso(ts),
                "data": {
                    "instant": {"details": {"air_temperature": base + (h % 24) as f64 / 2.0, "apparent_air_temperature": base + (h % 24) as f64 / 2.0 - 2.5, "relative_humidity": 80.0, "wind_speed": 5.0}},
                    "next_1_hours": {
                        "summary": {"symbol_code": if h < 24 { "partlycloudy_day" } else { "lightrainshowers_day" }},
                        "details": {"precipitation_amount": 0.2, "probability_of_precipitation": if h < 24 { 10.0 } else { 70.0 }}
                    }
                }
            })
        })
        .collect();
    json!({"type": "Feature", "properties": {"timeseries": series}})
}

#[test]
fn the_symbols_become_wmo_codes() {
    for (symbol, code) in [
        ("clearsky_day", 0),
        ("clearsky_night", 0),
        ("fair_day", 1),
        ("partlycloudy_night", 2),
        ("cloudy", 3),
        ("fog", 45),
        ("lightrain", 61),
        ("rain", 63),
        ("heavyrain", 65),
        ("lightrainshowers_day", 80),
        ("rainshowers_night", 81),
        ("heavyrainshowers_day", 82),
        ("sleet", 66),
        ("heavysleetshowers_day", 67),
        ("lightsnow", 71),
        ("snow", 73),
        ("heavysnow", 75),
        ("snowshowers_day", 85),
        ("heavysnowshowers_night", 86),
        ("rainandthunder", 95),
        ("lightssnowshowersandthunder_day", 95),
    ] {
        assert_eq!(wmo(symbol), Some(code), "{symbol}");
    }
    assert_eq!(wmo("unknown"), None);
}

#[test]
fn now_today_and_tomorrow() {
    let data = sample(2.0);
    // 10:30 UTC at Oslo (10.75° E, 43 minutes ahead in solar time).
    let n = now_of(&data, MIDNIGHT + 10 * 3600 + 1800, 10.75);
    assert_eq!(n["temperature"], json!(7.0), "the step of 10:00");
    assert_eq!((n["humidity"].clone(), n["wind"].clone(), n["code"].clone()), (json!(80.0), json!(18.0), json!(2)), "5 m/s = 18 km/h");
    assert_eq!(n["precipitation"], json!(0.2));
    // Solar day: from 23:17 UTC the day before; the first steps of the next UTC day are still today.
    assert_eq!((n["today_min"].clone(), n["today_max"].clone()), (json!(2.0), json!(13.5)));
    assert_eq!(n["tomorrow_code"], json!(80));
    assert_eq!(n["apparent"], json!(4.5));
    assert_eq!(n["credit"], json!("MET Norway"), "CC BY 4.0: credited under the forecast");
}

#[test]
fn the_next_hours() {
    let hours = hours_of(&sample(0.0), MIDNIGHT + 1800);
    let list = hours.as_array().unwrap();
    assert_eq!(list.len(), 25, "the hour under way and the next 24 hours, as Open-Meteo's");
    assert_eq!(list[0], json!({"ts": MIDNIGHT, "temperature": 0.0, "code": 2, "precipitation_probability": 10.0}));
    assert_eq!(list[24]["code"], json!(80));
}

#[test]
fn the_six_hour_summaries_are_read_when_there_is_no_hour() {
    let data = json!({"properties": {"timeseries": [
        {"time": iso(MIDNIGHT), "data": {"instant": {"details": {"air_temperature": 4.0}}, "next_6_hours": {"summary": {"symbol_code": "snow"}, "details": {"precipitation_amount": 3.0}}}}
    ]}});
    let n = now_of(&data, MIDNIGHT + 60, 0.0);
    assert_eq!((n["code"].clone(), n["precipitation"].clone()), (json!(73), json!(3.0)));
}

#[test]
fn the_queries_go_to_met_no_with_a_user_agent() {
    testing::reset();
    testing::set_now(MIDNIGHT + 1800);
    testing::respond("GET", "api.met.no/weatherapi/locationforecast/2.0/complete", |headers, _| {
        let named = headers.iter().any(|(k, v)| k.eq_ignore_ascii_case("user-agent") && v.starts_with("Breezone"));
        breezone_module_sdk::host::Answer { status: if named { 200 } else { 403 }, headers: vec![], body: sample(1.0).to_string().into_bytes() }
    });
    let n = Met::query("weather.forecast@1", "now", json!({"lat": 45.899_247_1, "lon": 6.129_384})).unwrap();
    assert_eq!(n["temperature"], json!(1.0));
    assert!(testing::requests()[0].ends_with("lat=45.8992&lon=6.1294"), "4 decimals: {:?}", testing::requests());
    Met::query("weather.forecast@1", "hours", json!({"lat": 45.899_247_1, "lon": 6.129_384})).unwrap();
    assert_eq!(testing::requests().len(), 1, "the two queries of a reading share Met.no's answer");
    assert!(Met::query("weather.forecast@1", "now", json!({"lat": 400})).is_err());
    assert!(matches!(Met::query("weather.warnings@1", "current", json!({})), Err(Error::Unsupported(_))));
}

/// Two homes far apart (two installations): each gets the forecast of its own place, never the
/// one kept for the other.
#[test]
fn nothing_leaks_between_two_places() {
    testing::reset();
    testing::set_now(MIDNIGHT + 1800);
    testing::answer_json("GET", "lat=45.9000&lon=6.1000", &sample(-3.0));
    testing::answer_json("GET", "lat=59.9100&lon=10.7500", &sample(-12.0));
    let annecy = Met::query("weather.forecast@1", "now", json!({"lat": 45.9, "lon": 6.1})).unwrap();
    let oslo = Met::query("weather.forecast@1", "now", json!({"lat": 59.91, "lon": 10.75})).unwrap();
    assert_eq!((annecy["temperature"].clone(), oslo["temperature"].clone()), (json!(-3.0), json!(-12.0)));
    let again = Met::query("weather.forecast@1", "hours", json!({"lat": 45.9, "lon": 6.1})).unwrap();
    assert_eq!(again[0]["temperature"], json!(-3.0), "Annecy asked again after Oslo");
}

#[test]
fn an_error_of_met_no_is_unreachable() {
    testing::reset();
    testing::answer("GET", "api.met.no", 429, b"slow down".to_vec());
    assert!(matches!(Met::query("weather.forecast@1", "now", json!({"lat": 1.0, "lon": 2.0})), Err(Error::Unreachable(_))));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = breezone_module_sdk::serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["provides"]["services"], json!(["weather.forecast@1.0"]));
}
