use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn device_info(serial: &str, tv: bool, power: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<device-info>\n<udn>015e5108-9000-1046-8035-b0a737964dfb</udn>\n<serial-number>{serial}</serial-number>\n\
         <device-id>S0A3B8000000</device-id>\n<model-name>{}</model-name>\n<user-device-name>Salon</user-device-name>\n<is-tv>{tv}</is-tv>\n\
         <software-version>12.5.0</software-version>\n<power-mode>{power}</power-mode>\n</device-info>",
        if tv { "TCL 55S455" } else { "Roku Ultra" }
    )
}

const APPS: &str = r#"<?xml version="1.0" encoding="UTF-8" ?>
<apps>
<app id="tvinput.hdmi1" type="tvin" version="1.0.0">Console</app>
<app id="tvinput.dtv" type="tvin" version="1.0.0">Antenne</app>
<app id="12" type="appl" version="4.1.218">Netflix</app>
<app id="837" type="appl" version="2.0.0">YouTube</app>
<app id="2285" type="appl" version="6.2">Hulu &amp; Live</app>
</apps>"#;

fn roku(at: &str, serial: &str, tv: bool, power: &str, active: &str) {
    testing::answer("GET", &format!("http://{at}:8060/query/device-info"), 200, device_info(serial, tv, power));
    testing::answer("GET", &format!("http://{at}:8060/query/apps"), 200, APPS);
    testing::answer("GET", &format!("http://{at}:8060/query/active-app"), 200, format!("<active-app>{active}</active-app>"));
    testing::answer("POST", &format!("http://{at}:8060/"), 200, "");
}

fn source(at: &str) -> Roku {
    testing::open(json!({"host": at}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn posted() -> Vec<String> {
    testing::requests().into_iter().filter(|r| r.starts_with("POST")).collect()
}

#[test]
fn a_roku_tv() {
    testing::reset();
    roku("10.0.0.30", "X01700ABCDEF", true, "PowerOn", "<app id=\"tvinput.hdmi1\" type=\"tvin\">Console</app>");
    let r = source("10.0.0.30");
    let d = r.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("roku-x01700abcdef"));
    assert_eq!(d.devices[0].name, "Salon");
    let states = testing::check(&r, MANIFEST);
    let tv = &states["tv"];
    assert_eq!(tv["on"], json!(true));
    assert_eq!(tv["input"], json!("Console"));
    assert_eq!(tv["inputs"], json!(["Console", "Antenne"]));
    assert_eq!(tv["apps"], json!(["Netflix", "YouTube", "Hulu & Live"]));

    r.act("tv", "media.tv", "launch_app", &params(json!({"app": "youtube"}))).unwrap();
    r.act("tv", "media.tv", "select_input", &params(json!({"input": "Antenne"}))).unwrap();
    r.act("tv", "media.tv", "key", &params(json!({"key": "ok"}))).unwrap();
    r.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    r.act("tv", "media.tv", "set", &params(json!({"muted": true}))).unwrap();
    assert_eq!(
        posted(),
        [
            "POST http://10.0.0.30:8060/launch/837",
            "POST http://10.0.0.30:8060/launch/tvinput.dtv",
            "POST http://10.0.0.30:8060/keypress/Select",
            "POST http://10.0.0.30:8060/keypress/PowerOff",
            "POST http://10.0.0.30:8060/keypress/VolumeMute",
        ]
    );
    assert!(matches!(r.act("tv", "media.tv", "set", &params(json!({"volume": 30}))), Err(Error::Unsupported(_))));
    assert!(matches!(r.act("tv", "media.tv", "launch_app", &params(json!({"app": "Disney+"}))), Err(Error::Invalid(_))));
}

#[test]
fn a_tv_in_standby_and_a_player() {
    testing::reset();
    roku("10.0.0.31", "A1", true, "DisplayOff", "");
    let states = testing::check(&source("10.0.0.31"), MANIFEST);
    assert_eq!(states["tv"]["on"], json!(false));
    assert!(!states["tv"].contains_key("app"));
    assert!(!testing::requests().iter().any(|r| r.contains("active-app")), "nothing asked of a TV in standby");

    roku("10.0.0.32", "B2", false, "PowerOn", "<app id=\"12\" type=\"appl\">Netflix</app>");
    let player = source("10.0.0.32");
    let states = testing::check(&player, MANIFEST);
    assert_eq!(states["tv"]["on"], json!(true));
    assert_eq!(states["tv"]["app"], json!("Netflix"));
    assert!(matches!(player.act("tv", "media.tv", "set", &params(json!({"on": false}))), Err(Error::Unsupported(_))));
}

#[test]
fn control_refused_or_another_roku() {
    testing::reset();
    testing::answer("GET", "http://10.0.0.33:8060/query/device-info", 403, "");
    assert!(matches!(source("10.0.0.33").describe(), Err(Error::Invalid(m)) if m.contains("Control by mobile apps")));
    roku("10.0.0.34", "C3", false, "PowerOn", "");
    let moved: Roku = testing::open(json!({"host": "10.0.0.34", "device_id": "zz"}), None);
    assert!(matches!(moved.describe(), Err(Error::Unreachable(m)) if m.contains("another")));
}

#[test]
fn found_on_its_port() {
    testing::reset();
    roku("10.0.0.35", "D4", true, "PowerOn", "");
    let f = Roku::identify("10.0.0.35", None).unwrap();
    assert_eq!(f.model, "TCL 55S455");
    assert_eq!(f.device_id.as_deref(), Some("d4"));
    testing::answer("GET", "http://10.0.0.36:8060/query/device-info", 200, "<html>not a roku</html>");
    assert!(Roku::identify("10.0.0.36", None).is_none());
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    roku("10.0.1.30", "MINE", true, "PowerOn", "");
    roku("10.0.2.30", "THEIRS", true, "PowerOn", "");
    let mine = source("10.0.1.30");
    mine.describe().unwrap();
    mine.read().unwrap();
    mine.act("tv", "media.tv", "key", &params(json!({"key": "home"}))).unwrap();
    assert!(testing::requests().iter().all(|r| r.contains("10.0.1.30")), "{:?}", testing::requests());
}
