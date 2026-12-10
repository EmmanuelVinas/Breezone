use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// What `upsc` shows of an Eaton on mains, charging, its battery to be replaced, two outlets of
/// which one can be switched.
const EATON: &[(&str, &str)] = &[
    ("battery.charge", "87"),
    ("battery.runtime", "1950"),
    ("device.mfr", "EATON"),
    ("device.model", "Ellipse PRO 1200"),
    ("device.serial", "G355E07021"),
    ("input.voltage", "231.0"),
    ("outlet.1.desc", "PowerShare Outlet 1"),
    ("outlet.1.status", "on"),
    ("outlet.1.switchable", "yes"),
    ("outlet.2.status", "on"),
    ("outlet.2.switchable", "no"),
    ("ups.firmware", "01.14.0021"),
    ("ups.load", "18"),
    ("ups.realpower.nominal", "750"),
    ("ups.status", "OL CHRG RB"),
];

const EATON_CMDS: &[&str] = &["beeper.disable", "beeper.mute", "load.off", "outlet.1.load.off", "outlet.1.load.on", "test.battery.start.deep", "test.battery.start.quick"];

/// An APC on battery after a power cut, its power measured.
const APC: &[(&str, &str)] = &[
    ("battery.charge", "64.0"),
    ("battery.runtime", "720"),
    ("ups.mfr", "American Power Conversion"),
    ("ups.model", "Back-UPS ES 700G"),
    ("ups.realpower", "212"),
    ("ups.status", "OB DISCHRG"),
];

fn list(ups: &[(&str, &str)]) -> String {
    let mut s = String::from("BEGIN LIST UPS\n");
    for (name, desc) in ups {
        s += &format!("UPS {name} {}\n", quoted(desc));
    }
    s + "END LIST UPS\n"
}

fn vars(ups: &str, vars: &[(&str, &str)]) -> String {
    let mut s = format!("BEGIN LIST VAR {ups}\n");
    for (k, v) in vars {
        s += &format!("VAR {ups} {k} {}\n", quoted(v));
    }
    s + &format!("END LIST VAR {ups}\n")
}

fn cmds(ups: &str, cmds: &[&str]) -> String {
    let mut s = format!("BEGIN LIST CMD {ups}\n");
    for c in cmds {
        s += &format!("CMD {ups} {c}\n");
    }
    s + &format!("END LIST CMD {ups}\n")
}

const BYE: &str = "OK Goodbye\n";

/// A server on the bench: every answer it may give, the lists found by their header.
fn server(host: &str, answer: String) {
    testing::answer_exchange(&format!("tcp://{host}:"), answer + BYE);
}

/// What was written to the server at `host`, each connection as its lines.
fn written(host: &str) -> Vec<Vec<String>> {
    testing::exchanged().into_iter().filter(|(u, _)| u.contains(&format!("//{host}:"))).map(|(_, b)| String::from_utf8_lossy(&b).lines().map(str::to_string).collect()).collect()
}

#[test]
fn the_words_of_a_line() {
    assert_eq!(words(r#"VAR ups ups.mfr "American Power \"APC\" \\ Co""#), vec!["VAR", "ups", "ups.mfr", r#"American Power "APC" \ Co"#]);
    assert_eq!(words(r#"UPS eaton """#), vec!["UPS", "eaton", ""]);
    assert_eq!(quoted(r#"pa"ss\word"#), r#""pa\"ss\\word""#);
    assert_eq!(address("192.168.1.20"), "tcp://192.168.1.20:3493");
    assert_eq!(address("nas.local:3500"), "tcp://nas.local:3500");
    assert_eq!(address("[fd00::5]:3500"), "tcp://[fd00::5]:3500");
    assert_eq!(address("[fd00::5]"), "tcp://[fd00::5]:3493");
    assert_eq!(address("fd00::5"), "tcp://[fd00::5]:3493");
    let r = replies("ERR DATA-STALE\nBEGIN LIST VAR a\nVAR a x \"1\"\nEND LIST VAR a\nOK\nOK Goodbye\n");
    assert_eq!(r, vec![Reply::Err("DATA-STALE".into()), Reply::List("VAR a".into(), vec![vec!["VAR".into(), "a".into(), "x".into(), "1".into()]]), Reply::Ok]);
}

/// A UPS read without a user: a battery with the power it supplies, its runtime, its load, on
/// mains, its battery to replace; no buttons nor outlets.
#[test]
fn a_ups_and_its_measures() {
    testing::reset();
    server("10.0.0.20", list(&[("eaton", "Description unavailable")]) + &vars("eaton", EATON));
    let nut: Nut = testing::open(json!({"host": "10.0.0.20"}), None);
    let states = testing::check(&nut, MANIFEST);
    let d = nut.describe().unwrap();
    assert_eq!(d.model, "EATON Ellipse PRO 1200");
    assert_eq!(d.firmware.as_deref(), Some("01.14.0021"));
    let refs: Vec<&str> = d.devices.iter().map(|d| d.reference.as_str()).collect();
    assert_eq!(refs, vec!["eaton", "eaton#runtime", "eaton#load", "eaton#on_battery", "eaton#replace_battery"]);
    assert_eq!(d.devices[0].kind, "battery");
    assert_eq!(d.devices[0].traits, vec!["energy.battery@1", "energy.power@1"]);
    assert_eq!(d.devices[1].name, "EATON Ellipse PRO 1200 – autonomie");
    let ups = &states["eaton"];
    assert_eq!((ups["soc"].clone(), ups["status"].clone()), (json!(87), json!("charging")));
    assert_eq!((ups["power"].clone(), ups["voltage"].clone()), (json!(135.0), json!(231.0)), "18 % of 750 W");
    assert_eq!(states["eaton#runtime"]["value"], json!(32.5));
    assert_eq!(states["eaton#runtime"]["unit"], json!("min"));
    assert_eq!(states["eaton#load"]["value"], json!(18.0));
    assert_eq!(states["eaton#on_battery"]["code"], json!("no"));
    assert_eq!(states["eaton#replace_battery"]["code"], json!("yes"));
    // Read on: the UPS listed again (one may have been added), then their variables.
    let before = testing::exchanged().len();
    nut.read().unwrap();
    let after = written("10.0.0.20");
    assert_eq!(testing::exchanged().len(), before + 2);
    assert_eq!(after[after.len() - 2], vec!["LIST UPS".to_string(), "LOGOUT".into()]);
    assert_eq!(after.last().unwrap(), &vec!["LIST VAR eaton".to_string(), "LOGOUT".into()]);
    assert!(after.iter().flatten().all(|l| !l.starts_with("USERNAME")), "no user, none sent: {after:?}");
}

/// Two UPS on a server; one is on battery (a power cut), the other's driver lost it: its
/// devices are unavailable, the first one is still read.
#[test]
fn a_power_cut_and_a_ups_lost() {
    testing::reset();
    // The server answers each reading in two connections: the list of the UPS, then their
    // variables (the second one refused).
    let listed =
        || testing::queue_exchanges(vec![(list(&[("apc", "Bureau"), ("old", "")]) + BYE).into_bytes(), (vars("apc", APC) + "ERR DRIVER-NOT-CONNECTED\n" + BYE).into_bytes()]);
    server("10.0.0.21", vars("apc", APC) + "ERR DRIVER-NOT-CONNECTED\n");
    let nut: Nut = testing::open(json!({"host": "10.0.0.21"}), None);
    listed();
    listed();
    let states = testing::check(&nut, MANIFEST);
    listed();
    assert_eq!(nut.describe().unwrap().model, "Serveur NUT");
    assert_eq!(states["apc"]["status"], json!("discharging"));
    assert_eq!(states["apc"]["power"], json!(212.0));
    assert_eq!(states["apc#on_battery"]["code"], json!("yes"));
    assert!(!states.contains_key("apc#load"), "no load given");
    assert!(states.keys().all(|k| !k.starts_with("old")), "{:?}", states.keys());
    listed();
    let d = nut.describe().unwrap();
    assert_eq!(d.devices.iter().find(|d| d.reference == "apc").unwrap().name, "Bureau");
    assert!(d.devices.iter().all(|d| !d.reference.starts_with("old")), "never read: described once it is");
    listed();
    let diag = nut.diagnostic().unwrap();
    assert_eq!(diag["ups"][1]["missing"], json!("DRIVER-NOT-CONNECTED"));
    // Only the UPS asked for.
    listed();
    let one: Nut = testing::open(json!({"host": "10.0.0.21", "ups": "apc"}), None);
    assert!(one.describe().unwrap().devices.iter().all(|d| d.reference.starts_with("apc")));
    listed();
    let other: Nut = testing::open(json!({"host": "10.0.0.21", "ups": "nope"}), None);
    assert!(matches!(other.describe(), Err(Error::Invalid(_))));
}

/// With a user: the beeper, the quick test and the outlet that can be switched, each sent with
/// the user, quoted; a refusal of the server is told.
#[test]
fn the_commands_with_a_user() {
    testing::reset();
    server("10.0.0.22", list(&[("eaton", "Baie")]) + &vars("eaton", EATON) + &cmds("eaton", EATON_CMDS));
    let nut: Nut = testing::open(json!({"host": "10.0.0.22", "username": "admin"}), Some(json!({"password": "s3\"cret"})));
    let states = testing::check(&nut, MANIFEST);
    let d = nut.describe().unwrap();
    let refs: Vec<&str> = d.devices.iter().map(|d| d.reference.as_str()).collect();
    assert_eq!(refs[5..], ["eaton#beeper_mute", "eaton#battery_test", "eaton#outlet1"]);
    assert_eq!(d.devices[7].name, "Baie – PowerShare Outlet 1");
    assert_eq!(states["eaton#outlet1"]["on"], json!(true));

    testing::queue_exchanges(vec![b"OK\nOK\nOK\nOK Goodbye\n".to_vec()]);
    nut.act("eaton#battery_test", "generic.button", "press", &Map::new()).unwrap();
    let mut off = Map::new();
    off.insert("on".into(), json!(false));
    testing::queue_exchanges(vec![b"OK\nOK\nOK TRACKING 1bd31808\nOK Goodbye\n".to_vec()]);
    nut.act("eaton#outlet1", "switch.relay", "set", &off).unwrap();
    let w = written("10.0.0.22");
    assert_eq!(w[w.len() - 2], vec!["USERNAME \"admin\"", "PASSWORD \"s3\\\"cret\"", "INSTCMD eaton test.battery.start.quick", "LOGOUT"]);
    assert_eq!(w[w.len() - 1][2], "INSTCMD eaton outlet.1.load.off");

    testing::queue_exchanges(vec![b"OK\nOK\nERR ACCESS-DENIED\nOK Goodbye\n".to_vec()]);
    assert!(matches!(nut.act("eaton#beeper_mute", "generic.button", "press", &Map::new()), Err(Error::Invalid(_))));
    assert!(nut.act("eaton", "energy.battery", "set", &Map::new()).is_err());

    // Without a user, no buttons and no command.
    let reader: Nut = testing::open(json!({"host": "10.0.0.22"}), None);
    assert!(reader.describe().unwrap().devices.iter().all(|d| !d.traits.contains(&"generic.button@1".to_string()) && !d.reference.contains("outlet")));
    assert!(reader.act("eaton#beeper_mute", "generic.button", "press", &Map::new()).is_err());
    assert!(Nut::open(json!({"host": "10.0.0.22", "username": "admin"}), None).is_err(), "a user without a password");
    assert!(Nut::open(json!({"host": "nas\nLIST UPS"}), None).is_err());
    assert!(Nut::open(json!({"host": "nas", "ups": "a b"}), None).is_err());
}

/// The server refuses this address, or is not a NUT server.
#[test]
fn refusals() {
    testing::reset();
    server("10.0.0.23", "ERR ACCESS-DENIED\n".into());
    let nut: Nut = testing::open(json!({"host": "10.0.0.23"}), None);
    assert!(matches!(nut.describe(), Err(Error::Invalid(_))));
    server("10.0.0.24", "HTTP/1.1 400 Bad Request\n".into());
    let web: Nut = testing::open(json!({"host": "10.0.0.24"}), None);
    assert!(matches!(web.describe(), Err(Error::Unreachable(_))));
    assert!(Nut::identify("10.0.0.24", None).is_none());
}

/// A server found by the network search: its UPS, its serial number.
#[test]
fn identify() {
    testing::reset();
    server("10.0.0.25", list(&[("eaton", "")]) + &vars("eaton", EATON));
    let found = Nut::identify("10.0.0.25", None).unwrap();
    assert_eq!(found.model, "EATON Ellipse PRO 1200");
    assert_eq!(found.device_id.as_deref(), Some("G355E07021"));
    assert!(!found.unsupported);
    server("10.0.0.26", list(&[]));
    assert!(Nut::identify("10.0.0.26", None).unwrap().unsupported, "a server without a UPS");
}

/// Two homes, two servers: each source talks to its own only, shows its UPS only, and its
/// diagnostic holds neither the user nor the password.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    server("10.0.1.1", list(&[("eaton", "Maison A")]) + &vars("eaton", EATON) + &cmds("eaton", EATON_CMDS));
    server("10.0.2.1", list(&[("apc", "Maison B")]) + &vars("apc", APC));
    let a: Nut = testing::open(json!({"host": "10.0.1.1", "username": "alice"}), Some(json!({"password": "secret-a"})));
    let b: Nut = testing::open(json!({"host": "10.0.2.1"}), None);
    let da = a.describe().unwrap();
    let db = b.describe().unwrap();
    let sa: Vec<String> = a.read().unwrap().into_iter().map(|(r, _)| r).collect();
    let sb: Vec<String> = b.read().unwrap().into_iter().map(|(r, _)| r).collect();
    assert!(da.devices.iter().all(|d| d.reference.starts_with("eaton") && !d.name.contains("Maison B")));
    assert!(db.devices.iter().all(|d| d.reference.starts_with("apc") && !d.name.contains("Maison A")));
    assert!(sa.iter().all(|r| r.starts_with("eaton")) && sb.iter().all(|r| r.starts_with("apc")));
    assert!(b.act("eaton#beeper_mute", "generic.button", "press", &Map::new()).is_err(), "B cannot drive A's UPS");
    let wb = written("10.0.2.1");
    assert!(wb.iter().flatten().all(|l| !l.contains("alice") && !l.contains("secret-a") && !l.contains("eaton")), "{wb:?}");
    for (diag, other) in [(a.diagnostic().unwrap().to_string(), "apc"), (b.diagnostic().unwrap().to_string(), "eaton")] {
        assert!(!diag.contains("alice") && !diag.contains("secret-a") && !diag.contains(other), "{diag}");
    }
}

/// A small UPS that says neither its charge nor its power, an outlet that does not say its state:
/// no battery declared, no outlet; every state has the fields its traits require.
#[test]
fn a_ups_that_says_little() {
    testing::reset();
    let small: &[(&str, &str)] = &[("battery.runtime", "600"), ("outlet.1.switchable", "yes"), ("ups.status", "OL")];
    server("10.0.0.30", list(&[("qx", "")]) + &vars("qx", small) + &cmds("qx", &["outlet.1.load.on", "outlet.1.load.off"]));
    let nut: Nut = testing::open(json!({"host": "10.0.0.30", "username": "u"}), Some(json!({"password": "p"})));
    let states = testing::check(&nut, MANIFEST);
    let d = nut.describe().unwrap();
    assert!(d.devices.iter().all(|d| d.reference != "qx" && !d.reference.contains("outlet")), "{:?}", d.devices);
    assert!(!states.contains_key("qx") && !states.contains_key("qx#outlet1"));
    // Its power known, its charge not: a meter.
    server("10.0.0.31", list(&[("pw", "")]) + &vars("pw", &[("ups.realpower", "90"), ("ups.status", "OL")]));
    let pw: Nut = testing::open(json!({"host": "10.0.0.31"}), None);
    let states = testing::check(&pw, MANIFEST);
    assert_eq!(pw.describe().unwrap().devices[0].traits, vec!["energy.power@1"]);
    assert_eq!(states["pw"], json!({"power": 90.0}).as_object().unwrap().clone());
}

/// In a power cut, the power is shown under the voltage it supplies, not the mains it lost.
#[test]
fn the_voltage_it_supplies() {
    testing::reset();
    let cut: &[(&str, &str)] = &[("battery.charge", "90"), ("input.voltage", "0.0"), ("output.voltage", "230.0"), ("ups.realpower", "212"), ("ups.status", "OB DISCHRG")];
    server("10.0.0.32", list(&[("apc", "")]) + &vars("apc", cut));
    let nut: Nut = testing::open(json!({"host": "10.0.0.32"}), None);
    let states = testing::check(&nut, MANIFEST);
    assert_eq!(states["apc"]["voltage"], json!(230.0));
}

/// The main device keeps the traits it was described with: a reading that lacks its power leaves
/// it out, never with a field missing.
#[test]
fn a_reading_that_lacks_a_field() {
    testing::reset();
    server("10.0.0.33", list(&[("eaton", "")]) + &vars("eaton", EATON));
    let nut: Nut = testing::open(json!({"host": "10.0.0.33"}), None);
    nut.describe().unwrap();
    let no_load: Vec<(&str, &str)> = EATON.iter().copied().filter(|(k, _)| *k != "ups.load").collect();
    server("10.0.0.33", list(&[("eaton", "")]) + &vars("eaton", &no_load));
    let states: Vec<String> = nut.read().unwrap().into_iter().map(|(r, _)| r).collect();
    assert!(!states.contains(&"eaton".to_string()) && states.contains(&"eaton#on_battery".to_string()), "{states:?}");
}

/// A UPS added to the server later is read, so that its unknown references have it described; one
/// that goes leaves the others drivable.
#[test]
fn a_ups_added_then_one_gone() {
    testing::reset();
    server("10.0.0.34", list(&[("eaton", "")]) + &vars("eaton", EATON) + &cmds("eaton", EATON_CMDS));
    let nut: Nut = testing::open(json!({"host": "10.0.0.34", "username": "u"}), Some(json!({"password": "p"})));
    nut.describe().unwrap();
    server("10.0.0.34", list(&[("eaton", ""), ("apc", "")]) + &vars("eaton", EATON) + &vars("apc", APC) + &cmds("eaton", EATON_CMDS));
    let refs: Vec<String> = nut.read().unwrap().into_iter().map(|(r, _)| r).collect();
    assert!(refs.contains(&"apc".to_string()), "{refs:?}");
    // apc renamed between the listing and the reading: eaton still driven at once.
    testing::queue_exchanges(vec![(list(&[("eaton", ""), ("apc", "")]) + BYE).into_bytes(), (vars("eaton", EATON) + "ERR UNKNOWN-UPS\n" + BYE).into_bytes()]);
    nut.read().unwrap();
    testing::queue_exchanges(vec![b"OK\nOK\nOK\nOK Goodbye\n".to_vec()]);
    nut.act("eaton#outlet1", "switch.relay", "set", &json!({"on": true}).as_object().unwrap().clone()).unwrap();
}

/// The name of the UPS as typed, whatever its case; a server whose one UPS cannot be read is named
/// after it in the network search.
#[test]
fn names() {
    testing::reset();
    server("10.0.0.35", list(&[("eaton", "")]) + &vars("eaton", EATON));
    let nut: Nut = testing::open(json!({"host": "10.0.0.35", "ups": "Eaton"}), None);
    assert_eq!(nut.describe().unwrap().devices[0].reference, "eaton");
    server("10.0.0.36", list(&[("ups1", "Baie")]) + "ERR DRIVER-NOT-CONNECTED\n");
    assert_eq!(Nut::identify("10.0.0.36", None).unwrap().model, "Baie");
}
