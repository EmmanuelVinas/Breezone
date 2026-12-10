use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// A Twinkly on the bench: its mode, brightness, colour, movie, and the tokens it gave.
#[derive(Clone, Debug)]
struct Lights {
    mode: String,
    brightness: i64,
    rgb: (u8, u8, u8),
    movie: i64,
    tokens: u32,
    /// The token it takes; another is refused (401).
    valid: String,
}

type Bench = Rc<RefCell<Lights>>;

fn ok(v: Value) -> Answer {
    let mut v = v;
    v["code"] = json!(1000);
    Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
}

fn lights(host_: &str, name: &str, mac: &str) -> Bench {
    let l: Bench = Rc::new(RefCell::new(Lights { mode: "movie".into(), brightness: 80, rgb: (0, 0, 0), movie: 2, tokens: 0, valid: String::new() }));
    let base = format!("http://{host_}/xled/v1/");
    testing::answer_json(
        "GET",
        &format!("{base}gestalt"),
        &json!({"code": 1000, "device_name": name, "mac": mac, "product_code": "TWS250STP-B", "number_of_led": 250, "led_profile": "RGB", "firmware_version": "2.8.18"}),
    );
    let s = l.clone();
    testing::respond("POST", &format!("{base}login"), move |_, body| {
        let ask: Value = serde_json::from_slice(body).unwrap();
        assert_eq!(base64::engine::general_purpose::STANDARD.decode(ask["challenge"].as_str().unwrap()).unwrap().len(), 32);
        let mut l = s.borrow_mut();
        l.tokens += 1;
        l.valid = format!("token-{}", l.tokens);
        ok(json!({"authentication_token": l.valid, "authentication_token_expires_in": 14400, "challenge-response": "x"}))
    });
    let authed = |l: &Bench, headers: &[(&str, &str)]| headers.iter().any(|(k, v)| *k == "X-Auth-Token" && *v == l.borrow().valid);
    let refused = || Answer { status: 401, headers: vec![], body: b"Invalid Token".to_vec() };
    for (method, path) in [
        ("POST", "verify"),
        ("GET", "led/mode"),
        ("POST", "led/mode"),
        ("GET", "led/out/brightness"),
        ("POST", "led/out/brightness"),
        ("GET", "led/color"),
        ("POST", "led/color"),
        ("GET", "movies"),
        ("GET", "movies/current"),
        ("POST", "movies/current"),
    ] {
        let s = l.clone();
        let path = path.to_string();
        testing::respond(method, &format!("{base}{path}"), move |headers, body| {
            if !authed(&s, headers) {
                return refused();
            }
            let ask: Value = if body.is_empty() { json!({}) } else { serde_json::from_slice(body).unwrap() };
            let mut l = s.borrow_mut();
            match (method, path.as_str()) {
                ("GET", "led/mode") => ok(json!({"mode": l.mode})),
                ("POST", "led/mode") => {
                    l.mode = ask["mode"].as_str().unwrap().into();
                    ok(json!({}))
                }
                ("GET", "led/out/brightness") => ok(json!({"mode": "enabled", "value": l.brightness})),
                ("POST", "led/out/brightness") => {
                    l.brightness = ask["value"].as_i64().unwrap();
                    ok(json!({}))
                }
                ("GET", "led/color") => ok(json!({"red": l.rgb.0, "green": l.rgb.1, "blue": l.rgb.2, "hue": 0, "saturation": 0, "value": 0})),
                ("POST", "led/color") => {
                    l.rgb = (ask["red"].as_u64().unwrap() as u8, ask["green"].as_u64().unwrap() as u8, ask["blue"].as_u64().unwrap() as u8);
                    ok(json!({}))
                }
                ("GET", "movies") => ok(
                    json!({"movies": [{"id": 1, "name": "Neige", "unique_id": "a", "leds_per_frame": 250}, {"id": 2, "name": "Arc-en-ciel ", "unique_id": "b"}], "available_frames": 100}),
                ),
                ("GET", "movies/current") => ok(json!({"id": l.movie, "name": if l.movie == 1 { "Neige" } else { "Arc-en-ciel" }})),
                ("POST", "movies/current") => {
                    l.movie = ask["id"].as_i64().unwrap();
                    ok(json!({}))
                }
                _ => ok(json!({})),
            }
        });
    }
    l
}

fn source(host_: &str) -> Twinkly {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn a_string_playing_an_effect() {
    testing::reset();
    let l = lights("10.0.0.40", "Sapin", "98:CD:AC:00:00:01");
    let t = source("10.0.0.40");
    let d = t.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("Twinkly TWS250STP-B", Some("twinkly-98cdac000001")));
    let states = testing::check(&t, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 80})));
    assert_eq!(states["effect"], params(json!({"value": "Arc-en-ciel", "options": ["Neige", "Arc-en-ciel"]})));
    assert_eq!(l.borrow().tokens, 1, "one token for all the requests");

    t.act("effect", "generic.select", "set", &params(json!({"value": "Neige"}))).unwrap();
    assert_eq!((l.borrow().movie, l.borrow().mode.as_str()), (1, "movie"));
    assert!(matches!(t.act("effect", "generic.select", "set", &params(json!({"value": "Feu"}))), Err(Error::Invalid(_))));
}

#[test]
fn colour_brightness_and_power() {
    testing::reset();
    let l = lights("10.0.0.41", "Fenêtre", "98:cd:ac:00:00:02");
    let t = source("10.0.0.41");
    t.act("light", "light", "set", &params(json!({"color": "#ff8000", "brightness": 40}))).unwrap();
    assert_eq!((l.borrow().rgb, l.borrow().brightness, l.borrow().mode.as_str()), ((255, 128, 0), 40, "color"));
    let states = testing::check(&t, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 40, "color": "#ff8000", "mode": "color"})));
    assert_eq!(states["effect"]["value"], json!(""));

    t.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(l.borrow().mode, "off");
    t.act("light", "light", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(l.borrow().mode, "movie", "back on with the saved effect");
    assert!(matches!(t.act("light", "light", "set", &params(json!({"color": "rouge"}))), Err(Error::Invalid(_))));
}

#[test]
fn a_token_refused_or_ended_is_asked_again() {
    testing::reset();
    let l = lights("10.0.0.42", "Rideau", "98:cd:ac:00:00:03");
    testing::set_now(1_000_000);
    let t = source("10.0.0.42");
    t.read().unwrap();
    // The lights restarted: the token is no longer known.
    l.borrow_mut().valid = "other".into();
    t.read().unwrap();
    assert_eq!(l.borrow().tokens, 2);
    // Four hours later it has ended.
    testing::set_now(1_000_000 + 14_400);
    t.read().unwrap();
    assert_eq!(l.borrow().tokens, 3);
}

#[test]
fn found_on_the_network_and_a_bad_address() {
    testing::reset();
    lights("10.0.0.43", "x", "98:CD:AC:00:00:04");
    let found = Twinkly::identify("10.0.0.43", None).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref()), ("Twinkly TWS250STP-B", Some("98:cd:ac:00:00:04")));
    assert!(Twinkly::identify("10.0.0.99", None).is_none());
    assert!(matches!(Twinkly::open(json!({"host": "x/y"}), None), Err(Error::Invalid(_))));
}

#[test]
fn two_installations_see_only_their_own_lights() {
    testing::reset();
    let a = lights("10.0.0.44", "Maison A", "98:cd:ac:00:00:05");
    let b = lights("10.0.0.45", "Maison B", "98:cd:ac:00:00:06");
    let ta = source("10.0.0.44");
    let tb = source("10.0.0.45");
    assert_eq!(ta.describe().unwrap().devices[0].name, "Maison A");
    assert_eq!(tb.describe().unwrap().devices[0].name, "Maison B");
    ta.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!((a.borrow().mode.as_str(), b.borrow().mode.as_str()), ("off", "movie"));
    assert_eq!(b.borrow().tokens, 0, "A's token is not asked of B");
    tb.read().unwrap();
    assert_eq!((a.borrow().tokens, b.borrow().tokens), (1, 1));
}
