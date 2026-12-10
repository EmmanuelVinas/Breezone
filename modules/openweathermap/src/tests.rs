use super::*;
use breezone_module_sdk::testing;

/// 2026-12-10 00:00 UTC.
const MIDNIGHT: i64 = 1_796_860_800;
/// Paris in winter: UTC+1.
const OFFSET: i64 = 3600;
const KEY: &str = "0123456789abcdef";

fn weather(id: i64) -> Value {
    json!([{"id": id, "main": "x", "description": "x", "icon": "01d"}])
}

/// One Call 3.0 for a place: 48 hours from midnight UTC and three days.
fn one_call(base: f64) -> Value {
    let hourly: Vec<Value> =
        (0..48).map(|h| json!({"dt": MIDNIGHT + h * 3600, "temp": base + (h % 24) as f64 / 2.0, "weather": weather(if h < 24 { 802 } else { 520 }), "pop": 0.25})).collect();
    // The days at their noon, local time.
    let daily: Vec<Value> = (0..3)
        .map(|d| json!({"dt": MIDNIGHT + d * 86_400 + 11 * 3600, "temp": {"min": base - 1.0 + d as f64, "max": base + 11.5 + d as f64}, "weather": weather(if d == 1 { 501 } else { 800 })}))
        .collect();
    json!({
        "lat": 48.85, "lon": 2.35, "timezone": "Europe/Paris", "timezone_offset": OFFSET,
        "current": {"dt": MIDNIGHT + 10 * 3600 + 1800, "temp": base + 5.0, "feels_like": base + 2.5, "humidity": 80, "wind_speed": 5.0, "weather": weather(300), "rain": {"1h": 0.4}},
        "hourly": hourly,
        "daily": daily
    })
}

/// The free APIs: the weather now and steps of 3 hours from midnight UTC, for two days.
fn free(base: f64) -> (Value, Value) {
    let current = json!({
        "dt": MIDNIGHT + 1800, "timezone": OFFSET,
        "main": {"temp": base, "feels_like": base - 3.0, "humidity": 90},
        "wind": {"speed": 2.5}, "weather": weather(741)
    });
    let list: Vec<Value> = (1..17)
        .map(|i| json!({"dt": MIDNIGHT + i * 3 * 3600, "main": {"temp": base + i as f64 * 3.0}, "weather": weather(if i < 8 { 803 } else { 601 }), "pop": i as f64 / 20.0}))
        .collect();
    (current, json!({"cod": "200", "list": list, "city": {"timezone": OFFSET}}))
}

#[test]
fn the_conditions_become_wmo_codes() {
    for (id, code) in [
        (200, 95),
        (232, 95),
        (300, 51),
        (301, 53),
        (302, 55),
        (500, 61),
        (501, 63),
        (502, 65),
        (511, 66),
        (520, 80),
        (521, 81),
        (522, 82),
        (531, 82),
        (600, 71),
        (601, 73),
        (602, 75),
        (611, 66),
        (613, 67),
        (620, 85),
        (622, 86),
        (701, 45),
        (741, 45),
        (800, 0),
        (801, 1),
        (802, 2),
        (803, 3),
        (804, 3),
    ] {
        assert_eq!(wmo(id), Some(code), "{id}");
    }
    assert_eq!((wmo(781), wmo(0)), (None, None), "a tornado has no WMO code of its own here");
}

#[test]
fn now_today_and_tomorrow_from_one_call() {
    let n = now_of(&Forecast::OneCall(one_call(2.0)), MIDNIGHT + 10 * 3600 + 1800);
    assert_eq!((n["temperature"].clone(), n["apparent"].clone(), n["humidity"].clone()), (json!(7.0), json!(4.5), json!(80.0)));
    assert_eq!((n["wind"].clone(), n["code"].clone(), n["precipitation"].clone()), (json!(18.0), json!(51), json!(0.4)), "5 m/s = 18 km/h");
    assert_eq!((n["today_min"].clone(), n["today_max"].clone()), (json!(1.0), json!(13.5)));
    assert_eq!((n["tomorrow_min"].clone(), n["tomorrow_max"].clone(), n["tomorrow_code"].clone()), (json!(2.0), json!(14.5), json!(63)));
    assert_eq!(n["credit"], json!("OpenWeather"), "CC BY-SA 4.0: credited under the forecast");
    // At 23:30 UTC it is already tomorrow in Paris.
    let late = now_of(&Forecast::OneCall(one_call(2.0)), MIDNIGHT + 23 * 3600 + 1800);
    assert_eq!(late["today_min"], json!(2.0), "the day of the place, not of UTC");
}

#[test]
fn the_next_hours_from_one_call() {
    let hours = hours_of(&Forecast::OneCall(one_call(0.0)), MIDNIGHT + 1800);
    let list = hours.as_array().unwrap();
    assert_eq!(list.len(), 25, "the hour under way and the next 24 hours, as Open-Meteo's");
    assert_eq!(list[0], json!({"ts": MIDNIGHT, "temperature": 0.0, "code": 2, "precipitation_probability": 25.0}));
    assert_eq!(list[24]["code"], json!(80));
}

#[test]
fn the_free_apis_give_the_same() {
    let (current, steps) = free(1.0);
    let f = Forecast::Free { current, steps };
    let n = now_of(&f, MIDNIGHT + 1800);
    assert_eq!((n["temperature"].clone(), n["apparent"].clone(), n["wind"].clone(), n["code"].clone()), (json!(1.0), json!(-2.0), json!(9.0), json!(45)));
    assert_eq!(n["precipitation"], json!(0.0), "no rain: OpenWeather leaves it out");
    // Paris's day: from 23:00 UTC the day before to 23:00 UTC; steps 3..21 h and now.
    assert_eq!((n["today_min"].clone(), n["today_max"].clone()), (json!(1.0), json!(22.0)));
    // Tomorrow: 24..45 h UTC that are before 23:00 UTC the next day: 00..21 h.
    assert_eq!((n["tomorrow_min"].clone(), n["tomorrow_max"].clone()), (json!(25.0), json!(46.0)));
    assert_eq!(n["tomorrow_code"], json!(73), "the step nearest its noon");

    let hours = hours_of(&f, MIDNIGHT + 1800);
    let list = hours.as_array().unwrap();
    assert_eq!(list.len(), 25);
    assert_eq!(list[0], json!({"ts": MIDNIGHT, "temperature": 1.0, "code": 45, "precipitation_probability": 5.0}), "before now: the weather now");
    // 01:00 between now (00:30, 1°) and 03:00 (4°): 1 + 3 × 0.5 / 2.5.
    assert_eq!(list[1]["temperature"], json!(1.6));
    assert_eq!((list[4]["temperature"].clone(), list[4]["code"].clone()), (json!(5.0), json!(3)), "04:00 between 03:00 and 06:00");
    assert_eq!(list[24]["ts"], json!(MIDNIGHT + 24 * 3600));
}

fn bench(key: &str) {
    testing::reset();
    testing::set_now(MIDNIGHT + 1800);
    testing::account("openweathermap", &json!({"api_key": key}));
}

#[test]
fn a_key_without_one_call_reads_the_free_apis() {
    bench(KEY);
    testing::answer("GET", "/data/3.0/onecall", 401, br#"{"cod":401,"message":"Please note that using One Call 3.0 requires a separate subscription"}"#.to_vec());
    let (current, steps) = free(4.0);
    testing::answer_json("GET", "/data/2.5/weather", &current);
    testing::answer_json("GET", "/data/2.5/forecast", &steps);
    let n = OpenWeatherMap::query("weather.forecast@1", "now", json!({"lat": 48.856_613, "lon": 2.352_222})).unwrap();
    assert_eq!(n["temperature"], json!(4.0));
    let asked = testing::requests();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert!(asked[0].contains("lat=48.8566&lon=2.3522&units=metric&appid=0123456789abcdef"), "{asked:?}");
    OpenWeatherMap::query("weather.forecast@1", "hours", json!({"lat": 48.856_613, "lon": 2.352_222})).unwrap();
    assert_eq!(testing::requests().len(), 3, "the two queries of a reading share the answer");
    // Later: One Call is not asked again before a day.
    testing::set_now(MIDNIGHT + 1800 + 3600);
    OpenWeatherMap::query("weather.forecast@1", "now", json!({"lat": 48.85, "lon": 2.35})).unwrap();
    assert!(!testing::requests()[3..].iter().any(|r| r.contains("onecall")), "{:?}", testing::requests());
    testing::set_now(MIDNIGHT + 1800 + 86_400 + 60);
    OpenWeatherMap::query("weather.forecast@1", "now", json!({"lat": 48.85, "lon": 2.35})).unwrap();
    assert!(testing::requests()[5].contains("onecall"), "asked again the next day: {:?}", testing::requests());
}

#[test]
fn a_key_with_one_call_reads_it_alone() {
    bench(KEY);
    testing::answer_json("GET", "/data/3.0/onecall", &one_call(3.0));
    let n = OpenWeatherMap::query("weather.forecast@1", "now", json!({"lat": 48.85, "lon": 2.35})).unwrap();
    assert_eq!(n["today_max"], json!(14.5));
    assert_eq!(testing::requests().len(), 1);
}

#[test]
fn a_refused_key_is_said_without_showing_it() {
    bench(KEY);
    testing::answer("GET", "api.openweathermap.org", 401, br#"{"cod":401,"message":"Invalid API key"}"#.to_vec());
    let e = OpenWeatherMap::query("weather.forecast@1", "now", json!({"lat": 1.0, "lon": 2.0})).unwrap_err();
    assert!(matches!(&e, Error::Invalid(m) if m.contains("deux heures") && !m.contains(KEY)), "{e:?}");
    let e = OpenWeatherMap::check().unwrap_err();
    assert!(matches!(&e, Error::Invalid(_)), "{e:?}");
    assert!(testing::requests().last().unwrap().contains("lat=48.8566&lon=2.3522"), "checked somewhere else than the home");

    testing::answer("GET", "api.openweathermap.org", 429, b"{}".to_vec());
    assert!(matches!(OpenWeatherMap::query("weather.forecast@1", "now", json!({"lat": 3.0, "lon": 2.0})), Err(Error::Unreachable(m)) if !m.contains(KEY)));

    bench("  ");
    assert!(matches!(OpenWeatherMap::check(), Err(Error::Invalid(_))));
    assert!(testing::requests().is_empty());
    assert!(matches!(OpenWeatherMap::query("weather.warnings@1", "current", json!({})), Err(Error::Unsupported(_))));
    assert!(OpenWeatherMap::query("weather.forecast@1", "now", json!({"lat": 400})).is_err());
}

/// Two homes far apart (two installations): each gets the forecast of its own place, never the
/// one kept for the other.
#[test]
fn nothing_leaks_between_two_places() {
    bench(KEY);
    testing::answer_json("GET", "onecall?lat=45.9000&lon=6.1000", &one_call(-3.0));
    testing::answer_json("GET", "onecall?lat=59.9100&lon=10.7500", &one_call(-12.0));
    let annecy = OpenWeatherMap::query("weather.forecast@1", "now", json!({"lat": 45.9, "lon": 6.1})).unwrap();
    let oslo = OpenWeatherMap::query("weather.forecast@1", "now", json!({"lat": 59.91, "lon": 10.75})).unwrap();
    assert_eq!((annecy["temperature"].clone(), oslo["temperature"].clone()), (json!(2.0), json!(-7.0)));
    let again = OpenWeatherMap::query("weather.forecast@1", "hours", json!({"lat": 45.9, "lon": 6.1})).unwrap();
    assert_eq!(again[0]["temperature"], json!(-3.0), "Annecy asked again after Oslo");
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = breezone_module_sdk::serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["provides"]["services"], json!(["weather.forecast@1.0"]));
    assert_eq!(m["roles"], json!(["account", "service"]));
}
