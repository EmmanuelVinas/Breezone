use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn module(kind: Kind, measures: bool) -> Module {
    Module { bridge: Some("g".into()), measures, ..Module::new("h", "m", "Volet salon", kind) }
}

#[test]
fn the_power_of_a_line_of_the_ecometer_is_its_last_whole_half_hour_with_its_time() {
    let body = json!([{"beg_time": 900, "step_time": 1800, "value": [[100, null, null, null], [null, null, 200, 50], [null, null, 10, null]]}]);
    let told = |power, end, over| Some(Told { end, over, power });
    assert_eq!(last_power(&body, 5000, None), told(500.0, 3600, 1800), "250 Wh in half an hour: 500 W; the third is not over");
    assert_eq!(last_power(&body, 5400, Some(3600)), told(20.0, 5400, 1800));
    assert_eq!(last_power(&json!([]), 5000, None), None);
}

#[test]
fn half_hours_told_together_make_one_period() {
    let body = json!([{"beg_time": 900, "step_time": 1800, "value": [[100], [250], [10]]}]);
    // The first half hour was given; the two after it came at once: 260 Wh in an hour.
    assert_eq!(last_power(&body, 6000, Some(1800)), Some(Told { end: 5400, over: 3600, power: 260.0 }));
    // At the start, only the last one.
    assert_eq!(last_power(&body, 6000, None), Some(Told { end: 5400, over: 1800, power: 20.0 }));
}

#[test]
fn a_shutter_moving_and_a_line_of_the_ecometer() {
    let s = state_of(&module(Kind::Cover, false), &json!({"current_position": 20, "target_position": 100})).unwrap();
    assert_eq!((s["position"].clone(), s["moving"].clone(), s["stoppable"].clone()), (json!(20), json!("opening"), json!(true)));
    let s = state_of(&module(Kind::Cover, false), &json!({"current_position": 40, "target_position": -1})).unwrap();
    assert_eq!(s["moving"], "stopped", "-1: stopped where it is");
    let line = module(Kind::Power, true);
    assert_eq!(line.info().traits, ["energy.power@1"]);
    assert_eq!(kind_of("NLG"), None, "the gateway itself is not a device");
}

#[test]
fn a_home_is_read_and_a_shutter_stopped() {
    testing::reset();
    testing::access_token("t");
    testing::answer_json(
        "GET",
        "/api/homesdata",
        &json!({"body": {"homes": [{"id": "h1", "name": "Maison", "modules": [
            {"id": "g", "type": "NLG", "name": "Passerelle"},
            {"id": "v1", "type": "NLV", "name": "Volet salon", "bridge": "g"},
            {"id": "e1", "type": "NLE", "name": "Ecocompteur", "bridge": "g"}
        ]}]}}),
    );
    testing::answer_json(
        "GET",
        "/api/homestatus",
        &json!({"body": {"home": {"modules": [{"id": "v1", "current_position": 40, "target_position": -1, "reachable": true}, {"id": "e1", "reachable": true}]}}}),
    );
    let now = breezone_module_sdk::host::now();
    let beg = now - 3 * 1800;
    testing::answer_json("POST", "/api/getmeasure", &json!({"body": [{"beg_time": beg, "step_time": 1800, "value": [[400, null, null, null]]}]}));
    testing::answer_json("POST", "/api/setstate", &json!({"status": "ok"}));
    let n: Netatmo = testing::open(json!({}), None);
    let d = n.describe().unwrap();
    assert_eq!(d.devices.iter().map(|x| x.reference.as_str()).collect::<Vec<_>>(), ["h1/v1", "h1/e1"]);
    let state = testing::check(&n, MANIFEST);
    assert_eq!((state["h1/v1"]["position"].clone(), state["h1/e1"]["power"].clone()), (json!(40), json!(800.0)));
    assert_eq!((state["h1/e1"]["measured_at"].clone(), state["h1/e1"]["measured_over"].clone()), (json!(beg - 900 + 1800), json!(1800)), "the half hour it was");
    n.act("h1/v1", "cover.position", "stop", &Map::new()).unwrap();
    assert!(testing::requests().iter().any(|r| r == "POST https://api.netatmo.com/api/setstate"));
    assert!(Account::check().is_ok());
}

#[test]
fn without_an_account_nothing_is_reached() {
    testing::reset();
    let n: Netatmo = testing::open(json!({}), None);
    assert!(matches!(n.describe(), Err(Error::Unreachable(_))));
}

/// A home of Netatmo's own devices, as `homesdata` and `homestatus` tell it (after pyatmo's fixtures).
fn netatmo_home(now: i64) {
    testing::reset();
    testing::set_now(now);
    testing::access_token("t");
    testing::answer_json(
        "GET",
        "/api/homesdata",
        &json!({"body": {"homes": [{"id": "h1", "name": "Maison", "therm_setpoint_default_duration": 60,
        "persons": [{"id": "p1", "pseudo": "Jean"}], "coordinates": [1.4, 43.6],
        "rooms": [
            {"id": "r1", "name": "Salon", "module_ids": ["therm", "valve1"]},
            {"id": "r2", "name": "Chambre", "module_ids": ["valve2"]},
            {"id": "r3", "name": "Entrée", "module_ids": ["cam", "tag"]}
        ],
        "modules": [
            {"id": "relay", "type": "NAPlug", "name": "Relais"},
            {"id": "therm", "type": "NATherm1", "name": "Thermostat", "bridge": "relay", "room_id": "r1"},
            {"id": "valve1", "type": "NRV", "name": "Vanne salon", "bridge": "relay", "room_id": "r1"},
            {"id": "valve2", "type": "NRV", "name": "Vanne chambre", "bridge": "relay", "room_id": "r2"},
            {"id": "station", "type": "NAMain", "name": "Station"},
            {"id": "outdoor", "type": "NAModule1", "name": "Extérieur", "bridge": "station"},
            {"id": "wind", "type": "NAModule2", "name": "Anémomètre", "bridge": "station"},
            {"id": "rain", "type": "NAModule3", "name": "Pluviomètre", "bridge": "station"},
            {"id": "cam", "type": "NACamera", "name": "Caméra entrée"},
            {"id": "tag", "type": "NACamDoorTag", "name": "Porte d'entrée", "bridge": "cam"}
        ]}]}}),
    );
    testing::answer_json(
        "GET",
        "/api/homestatus",
        &json!({"body": {"home": {"id": "h1",
        "rooms": [
            {"id": "r1", "reachable": true, "therm_measured_temperature": 19.8, "therm_setpoint_temperature": 20.5, "therm_setpoint_mode": "schedule", "heating_power_request": 0},
            {"id": "r2", "reachable": true, "therm_measured_temperature": 17, "therm_setpoint_temperature": 7, "therm_setpoint_mode": "off", "heating_power_request": 0}
        ],
        "modules": [
            {"id": "relay", "type": "NAPlug", "wifi_strength": 42},
            {"id": "therm", "type": "NATherm1", "reachable": true, "boiler_status": true, "battery_state": "high"},
            {"id": "valve1", "type": "NRV", "reachable": true, "battery_state": "low"},
            {"id": "valve2", "type": "NRV", "reachable": true, "battery_state": "full"},
            {"id": "station", "type": "NAMain", "temperature": 18.9, "co2": 498, "humidity": 33, "noise": 47, "pressure": 1034.8},
            {"id": "outdoor", "type": "NAModule1", "reachable": true, "battery_state": "full", "temperature": 5.8, "humidity": 65},
            {"id": "wind", "type": "NAModule2", "reachable": true, "battery_state": "medium", "wind_strength": 12, "gust_strength": 30, "wind_angle": 270},
            {"id": "rain", "type": "NAModule3", "reachable": true, "battery_state": "medium", "sum_rain_1": 0.3, "sum_rain_24": 4.2},
            {"id": "cam", "type": "NACamera", "monitoring": "on", "vpn_url": "https://prodvpn-eu-2.netatmo.net/restricted/10.0.0.1/abc"},
            {"id": "tag", "type": "NACamDoorTag", "reachable": true, "status": "open", "battery_state": "high"}
        ]}}}),
    );
    testing::answer_json(
        "GET",
        "/api/getevents",
        &json!({"body": {"home": {"events": [
            {"id": "e1", "type": "connection", "time": now - 10, "module_id": "cam"},
            {"id": "e2", "type": "person", "time": now - 30, "module_id": "cam", "message": "<b>Jean</b> vu"},
            {"id": "e3", "type": "movement", "time": now - 3600, "module_id": "cam"}
        ]}}}),
    );
}

#[test]
fn the_heating_by_room_the_weather_station_the_camera_and_the_door_tag() {
    netatmo_home(1_800_000_000);
    let n: Netatmo = testing::open(json!({}), None);
    let d = n.describe().unwrap();
    let refs: Vec<&str> = d.devices.iter().map(|x| x.reference.as_str()).collect();
    for r in [
        "h1/room:r1",
        "h1/room:r2",
        "h1/station",
        "h1/station/noise",
        "h1/outdoor",
        "h1/wind/wind",
        "h1/wind/gust",
        "h1/wind/wind_angle",
        "h1/rain/rain_1h",
        "h1/rain/rain_24h",
        "h1/cam",
        "h1/tag",
    ] {
        assert!(refs.contains(&r), "{r} in {refs:?}");
    }
    assert!(!refs.iter().any(|r| r.ends_with("/therm") || r.ends_with("/valve1") || r.ends_with("/relay")), "the heating is shown by room: {refs:?}");
    let salon = d.devices.iter().find(|x| x.reference == "h1/room:r1").unwrap();
    assert_eq!((salon.name.as_str(), salon.kind.as_str(), salon.traits.clone()), ("Salon", "thermostat", vec!["climate.zone@1".to_string()]));
    assert_eq!(d.devices.iter().find(|x| x.reference == "h1/wind/gust").unwrap().name, "Anémomètre · rafales");

    let state = testing::check(&n, MANIFEST);
    let salon = &state["h1/room:r1"];
    assert_eq!((salon["on"].clone(), salon["room_temp"].clone(), salon["setpoint"].clone()), (json!(true), json!(19.8), json!(20.5)));
    assert_eq!((salon["demand"].clone(), salon["battery"].clone()), (json!(true), json!(25)), "the boiler heats; the lowest battery of its modules");
    assert_eq!((state["h1/room:r2"]["on"].clone(), state["h1/room:r2"]["mode"].clone()), (json!(false), json!("stop")));
    assert_eq!((state["h1/outdoor"]["temperature"].clone(), state["h1/outdoor"]["battery"].clone()), (json!(5.8), json!(100)));
    assert_eq!(state["h1/station"]["co2"], json!(498.0));
    assert_eq!((state["h1/station/noise"]["value"].clone(), state["h1/station/noise"]["unit"].clone()), (json!(47.0), json!("dB")));
    assert_eq!((state["h1/rain/rain_24h"]["value"].clone(), state["h1/wind/gust"]["unit"].clone()), (json!(4.2), json!("km/h")));
    let cam = &state["h1/cam"];
    assert_eq!((cam["online"].clone(), cam["motion"].clone(), cam["last_event"].clone()), (json!(true), json!(true), json!("Personne")));
    assert_eq!(cam["last_event_at"], json!(1_800_000_000 - 30), "a connection is not an event seen");
    assert_eq!(state["h1/tag"]["open"], json!(true));

    let rooms = n.rooms().unwrap();
    let salon = rooms.iter().find(|r| r.name == "Salon").unwrap();
    assert_eq!(salon.references, ["h1/room:r1"]);
    let entree = rooms.iter().find(|r| r.name == "Entrée").unwrap();
    assert_eq!(entree.references, ["h1/cam", "h1/tag"]);
}

#[test]
fn a_room_with_a_netatmo_thermostat_is_set_through_setroomthermpoint() {
    netatmo_home(1_800_000_000);
    let sent: Rc<RefCell<Vec<String>>> = Rc::default();
    let keep = sent.clone();
    testing::respond("POST", "/api/setroomthermpoint", move |_, body| {
        keep.borrow_mut().push(String::from_utf8_lossy(body).into_owned());
        breezone_module_sdk::host::Answer { status: 200, headers: vec![], body: br#"{"status":"ok"}"#.to_vec() }
    });
    let n: Netatmo = testing::open(json!({}), None);
    n.describe().unwrap();
    let set = |p: Value| n.act("h1/room:r1", "climate.zone", "set", p.as_object().unwrap());
    set(json!({"setpoint": 21.5})).unwrap();
    set(json!({"on": false})).unwrap();
    set(json!({"on": true})).unwrap();
    assert!(set(json!({})).is_err());
    let sent = sent.borrow();
    assert_eq!(sent[0], format!("home_id=h1&room_id=r1&mode=manual&temp=21.5&endtime={}", 1_800_000_000 + 3600), "for the home's default duration");
    assert_eq!(sent[1], "home_id=h1&room_id=r1&mode=off");
    assert_eq!(sent[2], "home_id=h1&room_id=r1&mode=home", "on again: back to its schedule");
}

#[test]
fn a_room_of_an_opentherm_thermostat_is_set_through_setstate() {
    testing::reset();
    testing::set_now(1_000);
    testing::access_token("t");
    testing::answer_json(
        "GET",
        "/api/homesdata",
        &json!({"body": {"homes": [{"id": "h1", "rooms": [{"id": "r1", "name": "Séjour", "module_ids": ["otm"]}],
            "modules": [{"id": "oth", "type": "OTH", "name": "Relais"}, {"id": "otm", "type": "OTM", "name": "Thermostat", "bridge": "oth"}]}]}}),
    );
    testing::answer_json("GET", "/api/homestatus", &json!({"body": {"home": {"rooms": [], "modules": []}}}));
    let sent: Rc<RefCell<Vec<String>>> = Rc::default();
    let keep = sent.clone();
    testing::respond("POST", "/api/setstate", move |_, body| {
        keep.borrow_mut().push(String::from_utf8_lossy(body).into_owned());
        breezone_module_sdk::host::Answer { status: 200, headers: vec![], body: br#"{"status":"ok"}"#.to_vec() }
    });
    let n: Netatmo = testing::open(json!({}), None);
    n.describe().unwrap();
    n.act("h1/room:r1", "climate.zone", "set", json!({"setpoint": 19}).as_object().unwrap()).unwrap();
    let body: Value = breezone_module_sdk::serde_json::from_str(&sent.borrow()[0]).unwrap();
    assert_eq!(body["home"]["rooms"][0], json!({"id": "r1", "therm_setpoint_mode": "manual", "therm_setpoint_temperature": 19.0, "therm_setpoint_end_time": 1_000 + 180 * 60}));
}

#[test]
fn the_picture_of_a_camera_is_its_live_snapshot() {
    netatmo_home(1_800_000_000);
    testing::answer("GET", "/live/snapshot_720.jpg", 200, b"\xff\xd8jpeg".to_vec());
    let n: Netatmo = testing::open(json!({}), None);
    n.describe().unwrap();
    n.read().unwrap();
    let p = n.picture("h1/cam").unwrap();
    assert_eq!((p.media_type.as_str(), p.data.as_slice()), ("image/jpeg", b"\xff\xd8jpeg".as_slice()));
    assert!(testing::requests().iter().any(|r| r == "GET https://prodvpn-eu-2.netatmo.net/restricted/10.0.0.1/abc/live/snapshot_720.jpg"));
}

#[test]
fn the_live_video_of_an_indoor_camera_is_its_hls_playlist() {
    netatmo_home(1_800_000_000);
    let n: Netatmo = testing::open(json!({}), None);
    n.describe().unwrap();
    assert_eq!(n.read().unwrap().into_iter().find(|(r, _)| r == "h1/cam").unwrap().1["live"], json!(true));
    let stream = Netatmo::live_stream(json!({}), None, "h1/cam").unwrap();
    assert_eq!(stream, json!({"url": "https://prodvpn-eu-2.netatmo.net/restricted/10.0.0.1/abc/live/files/high/index.m3u8"}));
    assert!(Netatmo::live_stream(json!({}), None, "h1/therm").is_err(), "not a camera");
    assert!(Netatmo::live_stream(json!({}), None, "h9/cam").is_err());

    let newer = Module::new("h", "c", "Caméra", Kind::Camera { doorbell: false });
    assert_eq!(state_of(&newer, &json!({"type": "NPC", "monitoring": "on", "vpn_url": "https://x"})).unwrap()["live"], json!(false), "WebRTC only");
}

#[test]
fn a_camera_switched_off_and_a_door_tag_that_does_not_know() {
    let cam = Module::new("h", "c", "Caméra", Kind::Camera { doorbell: false });
    assert_eq!(state_of(&cam, &json!({"monitoring": "off", "vpn_url": "https://x"})).unwrap()["online"], json!(false));
    assert_eq!(state_of(&cam, &json!({"monitoring": "on"})).unwrap()["online"], json!(false), "no address: not reached");
    let tag = Module::new("h", "t", "Porte", Kind::DoorTag);
    assert!(state_of(&tag, &json!({"status": "no_news"})).is_none());
    let events =
        last_events(&json!([{"type": "incoming_call", "time": 50, "module_id": "db"}, {"type": "outdoor", "time": 40, "module_id": "noc", "subevents": [{"type": "vehicle"}]}]));
    assert_eq!(events["db"], ("Sonnette", 50, false), "a ring is not a motion");
    assert_eq!(events["noc"], ("Véhicule", 40, true));
}

/// Two installations, each with its own Netatmo account: one never reaches the other's devices.
#[test]
fn nothing_of_another_installation_is_reached() {
    netatmo_home(1_800_000_000);
    let first: Netatmo = testing::open(json!({}), None);
    first.describe().unwrap();
    first.read().unwrap();

    testing::reset();
    testing::access_token("other");
    testing::answer_json("GET", "/api/homesdata", &json!({"body": {"homes": [{"id": "h2", "rooms": [], "modules": [{"id": "cam2", "type": "NOC", "name": "Jardin"}]}]}}));
    testing::answer_json("GET", "/api/homestatus", &json!({"body": {"home": {"modules": [{"id": "cam2", "monitoring": "on", "vpn_url": "https://other"}]}}}));
    testing::answer_json("GET", "/api/getevents", &json!({"body": {"home": {"events": []}}}));
    let second: Netatmo = testing::open(json!({}), None);
    let refs: Vec<String> = second.describe().unwrap().devices.into_iter().map(|d| d.reference).collect();
    assert_eq!(refs, ["h2/cam2", "h2/cam2/floodlight"]);
    second.read().unwrap();
    assert!(second.picture("h1/cam").is_err(), "the other account's camera");
    assert!(Netatmo::live_stream(json!({}), None, "h1/cam").is_err(), "nor its live video");
    assert!(second.act("h1/room:r1", "climate.zone", "set", json!({"setpoint": 30}).as_object().unwrap()).is_err());
    assert!(!testing::requests().iter().any(|r| r.contains("h1") || r.contains("netatmo.net/restricted/10.0.0.1")));
}

#[test]
fn the_diagnostic_shows_neither_who_lives_there_nor_where_nor_the_cameras_addresses() {
    netatmo_home(1_800_000_000);
    let n: Netatmo = testing::open(json!({}), None);
    let text = n.diagnostic().unwrap().to_string();
    for secret in ["Jean", "43.6", "prodvpn", "Salon", "Maison"] {
        assert!(!text.contains(secret), "{secret} in the diagnostic");
    }
    assert!(text.contains("NATherm1") && text.contains("therm_setpoint_mode"), "the shape stays");
}

/// A home with smoke and carbon monoxide alarms, an outdoor camera and pilot-wire radiators.
fn alarms_home(now: i64, events: Value) {
    testing::reset();
    testing::set_now(now);
    testing::access_token("t");
    testing::answer_json(
        "GET",
        "/api/homesdata",
        &json!({"body": {"homes": [{"id": "h1", "therm_setpoint_default_duration": 120,
        "rooms": [{"id": "r1", "name": "Bureau", "module_ids": ["nlc1", "nlc2", "plug"]}, {"id": "r2", "name": "Cuisine", "module_ids": ["nsd", "nco"]}],
        "modules": [
            {"id": "g", "type": "NLG", "name": "Passerelle"},
            {"id": "nlc1", "type": "NLC", "name": "Radiateur bureau", "bridge": "g", "appliance_type": "radiator"},
            {"id": "nlc2", "type": "NLC", "name": "Sèche-serviettes", "bridge": "g", "appliance_type": "radiator"},
            {"id": "plug", "type": "NLC", "name": "Prise bureau", "bridge": "g", "appliance_type": "other"},
            {"id": "nsd", "type": "NSD", "name": "Détecteur de fumée"},
            {"id": "nco", "type": "NCO", "name": "Détecteur de CO"},
            {"id": "noc", "type": "NOC", "name": "Jardin"}
        ]}]}}),
    );
    testing::answer_json(
        "GET",
        "/api/homestatus",
        &json!({"body": {"home": {"id": "h1",
        "rooms": [{"id": "r1", "reachable": true, "therm_setpoint_mode": "manual", "therm_setpoint_fp": "away"}],
        "modules": [
            {"id": "nlc1", "type": "NLC", "reachable": true, "on": true, "power": 900},
            {"id": "plug", "type": "NLC", "reachable": true, "on": false},
            {"id": "nsd", "type": "NSD"},
            {"id": "nco", "type": "NCO"},
            {"id": "noc", "type": "NOC", "monitoring": "on", "floodlight": "on", "vpn_url": "https://noc"}
        ]}}}),
    );
    testing::answer_json("GET", "/api/getevents", &json!({"body": {"home": {"events": events}}}));
}

#[test]
fn smoke_and_carbon_monoxide_come_from_the_events_and_are_kept() {
    let now = 1_800_000_000;
    alarms_home(
        now,
        json!([
            {"type": "smoke", "sub_type": 1, "time": now - 60, "module_id": "nsd"},
            {"type": "smoke", "sub_type": 0, "time": now - 600, "module_id": "nsd"},
            {"type": "co_detected", "sub_type": 2, "time": now - 900, "module_id": "nco"},
            {"type": "co_detected", "sub_type": 0, "time": now - 120, "module_id": "nco"}
        ]),
    );
    let n: Netatmo = testing::open(json!({}), None);
    let d = n.describe().unwrap();
    assert_eq!(d.devices.iter().find(|x| x.reference == "h1/nsd").unwrap().traits, ["sensor.smoke@1"]);
    let state = testing::check(&n, MANIFEST);
    assert_eq!(state["h1/nsd"]["smoke"], json!(true), "the last smoke event: detected");
    assert_eq!(state["h1/nco"]["code"], json!("no"), "the last CO event: cleared");

    // The alarm's events fall out of the last ones Netatmo gives back: what it told is kept.
    testing::answer_json("GET", "/api/getevents", &json!({"body": {"home": {"events": [{"type": "movement", "time": now, "module_id": "noc"}]}}}));
    let state: HashMap<String, State> = n.read().unwrap().into_iter().collect();
    assert_eq!(state["h1/nsd"]["smoke"], json!(true));
    testing::answer_json("GET", "/api/getevents", &json!({"body": {"home": {"events": [{"type": "smoke", "sub_type": 0, "time": now + 30, "module_id": "nsd"}]}}}));
    let state: HashMap<String, State> = n.read().unwrap().into_iter().collect();
    assert_eq!(state["h1/nsd"]["smoke"], json!(false), "cleared");
}

#[test]
fn the_pilot_wire_radiators_of_a_room_and_the_floodlight() {
    let now = 1_800_000_000;
    alarms_home(now, json!([]));
    let sent: Rc<RefCell<Vec<String>>> = Rc::default();
    let keep = sent.clone();
    testing::respond("POST", "/api/setstate", move |_, body| {
        keep.borrow_mut().push(String::from_utf8_lossy(body).into_owned());
        breezone_module_sdk::host::Answer { status: 200, headers: vec![], body: br#"{"status":"ok"}"#.to_vec() }
    });
    let n: Netatmo = testing::open(json!({}), None);
    let d = n.describe().unwrap();
    let refs: Vec<&str> = d.devices.iter().map(|x| x.reference.as_str()).collect();
    assert!(refs.contains(&"h1/room:r1/pilot_wire") && refs.contains(&"h1/plug") && refs.contains(&"h1/noc/floodlight"), "{refs:?}");
    assert!(!refs.contains(&"h1/nlc1") && !refs.contains(&"h1/nlc2"), "a radiator's outlet is not a relay: {refs:?}");
    let room = d.devices.iter().find(|x| x.reference == "h1/room:r1/pilot_wire").unwrap();
    assert_eq!((room.name.as_str(), room.traits.clone()), ("Bureau · radiateurs", vec!["climate.heater@1".to_string()]));

    let state = testing::check(&n, MANIFEST);
    assert_eq!(state["h1/room:r1/pilot_wire"]["mode"], json!("eco"));
    assert_eq!(state["h1/noc/floodlight"]["on"], json!(true));

    let select = |v: &str| n.act("h1/room:r1/pilot_wire", "climate.heater", "set", json!({"mode": v}).as_object().unwrap());
    select("comfort").unwrap();
    select("frost").unwrap();
    select("schedule").unwrap();
    assert!(select("turbo").is_err());
    n.act("h1/noc/floodlight", "light", "set", json!({"on": false}).as_object().unwrap()).unwrap();
    let sent: Vec<Value> = sent.borrow().iter().map(|s| breezone_module_sdk::serde_json::from_str(s).unwrap()).collect();
    assert_eq!(sent[0]["home"]["rooms"][0], json!({"id": "r1", "therm_setpoint_mode": "manual", "therm_setpoint_fp": "comfort", "therm_setpoint_end_time": now + 120 * 60}));
    assert_eq!(sent[1]["home"]["rooms"][0], json!({"id": "r1", "therm_setpoint_mode": "hg", "therm_setpoint_fp": "frost_guard"}));
    assert_eq!(sent[2]["home"]["rooms"][0], json!({"id": "r1", "therm_setpoint_mode": "home"}));
    assert_eq!(sent[3]["home"]["modules"][0], json!({"id": "noc", "floodlight": "auto"}), "off: back to lighting on a motion");
}
