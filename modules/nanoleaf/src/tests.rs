use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// What a Shapes controller tells (as in Nanoleaf's OpenAPI documentation).
fn controller(name: &str, serial: &str) -> Value {
    json!({
        "name": name, "serialNo": serial, "manufacturer": "Nanoleaf", "firmwareVersion": "9.2.4", "hardwareVersion": "1.0", "model": "NL42",
        "state": {
            "on": {"value": true},
            "brightness": {"value": 75, "max": 100, "min": 0},
            "hue": {"value": 120, "max": 360, "min": 0},
            "sat": {"value": 100, "max": 100, "min": 0},
            "ct": {"value": 4000, "max": 6500, "min": 1200},
            "colorMode": "effect"
        },
        "effects": {"select": "Northern Lights", "effectsList": ["Color Burst", "Flames", "Forest", "Northern Lights"]},
        "panelLayout": {"layout": {"numPanels": 7}}
    })
}

type Bench = Rc<RefCell<Vec<(String, Value)>>>;

/// A controller at `host` with token `token`: what it tells, and what it was told.
fn at(host_: &str, token: &str, state: Value) -> Bench {
    let told: Bench = Rc::new(RefCell::new(vec![]));
    let base = format!("http://{host_}:16021/api/v1/{token}/");
    testing::answer_json("GET", &base, &state);
    for path in ["state", "effects"] {
        let t = told.clone();
        testing::respond("PUT", &format!("{base}{path}"), move |_, body| {
            t.borrow_mut().push((path.to_string(), serde_json::from_slice(body).unwrap()));
            Answer { status: 204, headers: vec![], body: vec![] }
        });
    }
    told
}

fn source(host_: &str, serial: &str, token: &str) -> Nanoleaf {
    testing::open(json!({"host": host_, "device_id": serial}), Some(json!(token)))
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

use breezone_module_sdk::serde_json;

#[test]
fn colours_round_trip() {
    assert_eq!(hex_of(120.0, 100.0), "#00ff00");
    assert_eq!(hue_of("#ff0000"), Some((0, 100)));
    assert_eq!(hue_of("#8080ff"), Some((240, 50)));
    assert!(hue_of("bleu").is_none());
    assert!(!chosen("*Solid*") && chosen("Flames"));
}

#[test]
fn panels_playing_an_effect() {
    testing::reset();
    let told = at("10.0.0.50", "tok1", controller("Salon", "S19124C8036"));
    let n = source("10.0.0.50", "S19124C8036", "tok1");
    let d = n.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("Nanoleaf NL42", Some("nanoleaf-s19124c8036")));
    let states = testing::check(&n, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 75, "color_temp_min": 1200, "color_temp_max": 6500})));
    assert_eq!(states["effect"], params(json!({"value": "Northern Lights", "options": ["Color Burst", "Flames", "Forest", "Northern Lights"]})));

    n.act("effect", "generic.select", "set", &params(json!({"value": "Flames"}))).unwrap();
    assert_eq!(told.borrow().last().unwrap(), &("effects".to_string(), json!({"select": "Flames"})));
    assert!(matches!(n.act("effect", "generic.select", "set", &params(json!({"value": "Feu"}))), Err(Error::Invalid(_))));
}

#[test]
fn colour_white_and_power() {
    testing::reset();
    let mut c = controller("Bureau", "S1");
    c["state"]["colorMode"] = json!("hs");
    c["effects"]["select"] = json!("*Solid*");
    let told = at("10.0.0.51", "tok2", c.clone());
    let n = source("10.0.0.51", "S1", "tok2");
    let states = testing::check(&n, MANIFEST);
    assert_eq!((states["light"]["mode"].clone(), states["light"]["color"].clone()), (json!("color"), json!("#00ff00")));
    assert_eq!(states["effect"]["value"], json!(""));

    n.act("light", "light", "set", &params(json!({"color": "#ff0000", "brightness": 40, "transition_ms": 2000}))).unwrap();
    assert_eq!(told.borrow().last().unwrap().1, json!({"hue": {"value": 0}, "sat": {"value": 100}, "brightness": {"value": 40, "duration": 2}}));
    n.act("light", "light", "set", &params(json!({"on": false, "color_temp": 2700}))).unwrap();
    assert_eq!(told.borrow().last().unwrap().1, json!({"ct": {"value": 2700}, "on": {"value": false}}));

    c["state"]["colorMode"] = json!("ct");
    c["state"]["ct"]["value"] = json!(2700);
    testing::answer_json("GET", "http://10.0.0.51:16021/api/v1/tok2/", &c);
    let states = testing::check(&n, MANIFEST);
    assert_eq!((states["light"]["mode"].clone(), states["light"]["color_temp"].clone()), (json!("white"), json!(2700)));
}

#[test]
fn pairing_waits_for_the_button() {
    testing::reset();
    at("10.0.0.52", "newtok", controller("Couloir", "S2"));
    testing::answer("POST", "10.0.0.52:16021/api/v1/new", 403, "");
    assert!(matches!(Nanoleaf::pair("link", json!({"host": "10.0.0.52"})), Ok(Paired::Waiting(m)) if m.contains("bouton")));
    assert!(matches!(Nanoleaf::pair("link", json!({"host": "10.0.0.52", "lang": "es"})), Ok(Paired::Waiting(m)) if m.contains("botón")));
    testing::answer_json("POST", "10.0.0.52:16021/api/v1/new", &json!({"auth_token": "newtok"}));
    match Nanoleaf::pair("link", json!({"host": "10.0.0.52"})) {
        Ok(Paired::Done(s)) => {
            assert_eq!((s.secret.as_str(), s.name.as_str()), ("newtok", "Couloir"));
            assert_eq!(serde_json::from_str::<Value>(&s.config).unwrap(), json!({"host": "10.0.0.52", "device_id": "S2"}));
        }
        other => panic!("{other:?}"),
    }
    assert!(Nanoleaf::pair("start", json!({})).is_err());
    assert!(matches!(Nanoleaf::open(json!({"host": "10.0.0.52"}), None), Err(Error::Invalid(_))));
}

#[test]
fn a_token_refused_and_found_on_the_network() {
    testing::reset();
    testing::answer("GET", "http://10.0.0.53:16021/api/v1/old/", 401, "");
    assert!(matches!(source("10.0.0.53", "S3", "old").read(), Err(Error::Invalid(m)) if m.contains("pair")));
    let found = Nanoleaf::identify("10.0.0.53", Some(&json!({"txt": {"id": "AB:CD:EF:01:02:03", "md": "NL29", "srcvers": "9.2.4"}}))).unwrap();
    assert_eq!((found.model.as_str(), found.mac.as_deref()), ("Nanoleaf NL29", Some("ab:cd:ef:01:02:03")));
    testing::answer("GET", "http://10.0.0.53:16021/api/v1/", 401, "");
    assert_eq!(Nanoleaf::identify("10.0.0.53", None).unwrap().model, "Nanoleaf");
    assert!(Nanoleaf::identify("10.0.0.99", None).is_none());
}

#[test]
fn two_installations_see_only_their_own_panels() {
    testing::reset();
    let a = at("10.0.0.54", "ta", controller("Maison A", "SA"));
    let b = at("10.0.0.55", "tb", controller("Maison B", "SB"));
    let na = source("10.0.0.54", "SA", "ta");
    assert_eq!(na.describe().unwrap().devices[0].name, "Maison A");
    na.act("light", "light", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(a.borrow().len(), 1);
    assert!(b.borrow().is_empty());
    // Another controller at the address, or A's token at B: nothing is shown.
    assert!(source("10.0.0.54", "SB", "ta").describe().is_err());
    assert!(source("10.0.0.55", "SB", "ta").describe().is_err());
}
