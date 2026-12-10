use super::*;
use breezone_module_sdk::testing;

fn line(command: &str, message: &str, payload: Option<Value>) -> String {
    let mut v = json!({"heos": {"command": command, "result": "success", "message": message}});
    if let Some(p) = payload {
        v["payload"] = p;
    }
    format!("{v}\r\n")
}

fn fail(command: &str, message: &str) -> String {
    format!("{}\r\n", json!({"heos": {"command": command, "result": "fail", "message": message}}))
}

/// Two players, as pyheos' fixtures give them.
fn get_players(serial: &str) -> String {
    line(
        "player/get_players",
        "",
        Some(json!([
            {"name": "Salon", "pid": 1, "model": "HEOS Drive", "version": "1.493.180", "ip": "10.0.0.30", "network": "wired", "lineout": 1, "serial": serial},
            {"name": "Cuisine", "pid": 2, "model": "HEOS 3", "version": "1.493.180", "ip": "10.0.0.31", "network": "wifi", "lineout": 1, "serial": "B1A2C3D4E5F6"}
        ])),
    )
}

fn favorites() -> String {
    // The browse is first « under process », then answered; an event comes in between.
    format!(
        "{}{}{}",
        line("browse/browse", "command under process&sid=1028", None),
        format_args!("{}\r\n", json!({"heos": {"command": "event/player_volume_changed", "message": "pid=1&level=20&mute=off"}})),
        line(
            "browse/browse",
            "sid=1028&returned=2&count=2",
            Some(json!([{"name": "France Inter", "type": "station", "mid": "s1"}, {"name": "Jazz Radio", "type": "station", "mid": "s2"}]))
        ),
    )
}

fn state(groups: Value) -> String {
    [
        line("group/get_groups", "", Some(groups)),
        line("player/get_play_state", "pid=1&state=play", None),
        line("player/get_volume", "pid=1&level=25", None),
        line("player/get_mute", "pid=1&state=off", None),
        line(
            "player/get_now_playing_media",
            "pid=1",
            Some(json!({"type": "station", "song": "Le 7/9", "station": "France Inter", "album": "", "artist": "Nicolas Demorand", "mid": "s1", "sid": 3})),
        ),
        line("player/get_play_state", "pid=2&state=pause", None),
        line("player/get_volume", "pid=2&level=10", None),
        line("player/get_mute", "pid=2&state=on", None),
        line("player/get_now_playing_media", "pid=2", Some(json!({"type": "song", "song": "So What", "artist": "Miles Davis", "album": "Kind of Blue", "mid": "x", "sid": 1024}))),
    ]
    .concat()
}

fn open(host: &str, serial: Option<&str>) -> Heos {
    Heos::open(json!({"host": host, "device_id": serial}), None).unwrap()
}

fn written() -> Vec<String> {
    testing::exchanged().into_iter().map(|(_, d)| String::from_utf8(d).unwrap()).collect()
}

#[test]
fn the_messages_of_the_cli() {
    assert_eq!(message("pid=1&text=Rock%20%26%20Roll%3D1%25"), HashMap::from([("pid".into(), "1".into()), ("text".into(), "Rock & Roll=1%".into())]));
    assert_eq!(message("pid=1&text=50%"), HashMap::from([("pid".into(), "1".into()), ("text".into(), "50%".into())]));
    let r = replies(favorites().as_bytes());
    assert_eq!(r.len(), 1, "the notice and the event are left out");
    assert_eq!(r[0].payload[1]["name"], "Jazz Radio");
}

#[test]
fn a_heos_system_its_players_and_what_they_play() {
    testing::reset();
    testing::queue_exchanges(vec![
        get_players("A1B2C3D4E5F6").into_bytes(),
        state(json!([{"name": "Salon + Cuisine", "gid": 1, "players": [{"name": "Cuisine", "pid": 2, "role": "member"}, {"name": "Salon", "pid": 1, "role": "leader"}]}]))
            .into_bytes(),
        favorites().into_bytes(),
    ]);
    let h = open("10.0.0.30", Some("A1B2C3D4E5F6"));
    let d = h.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref(), d.identity.as_deref()), ("Denon HEOS · HEOS Drive", Some("1.493.180"), Some("heos-A1B2C3D4E5F6")));
    assert_eq!(d.devices.iter().map(|d| (d.reference.as_str(), d.name.as_str())).collect::<Vec<_>>(), [("player1", "Salon"), ("player2", "Cuisine")]);
    let r = h.read().unwrap();
    assert_eq!(
        Value::Object(r[0].1.clone()),
        json!({"model": "HEOS Drive", "playing": true, "volume": 25, "muted": false, "title": "Le 7/9", "artist": "Nicolas Demorand", "station": "France Inter",
               "source": "radio", "grouped": true, "group": "Cuisine", "speakers": ["Cuisine"], "favorites": ["France Inter", "Jazz Radio"]})
    );
    assert_eq!(
        Value::Object(r[1].1.clone()),
        json!({"model": "HEOS 3", "playing": false, "volume": 10, "muted": true, "title": "So What", "artist": "Miles Davis", "album": "Kind of Blue",
               "source": "music", "grouped": true, "group": "Salon", "speakers": ["Salon"], "favorites": ["France Inter", "Jazz Radio"]})
    );
    let w = written();
    assert_eq!(w[0], "heos://player/get_players\r\n");
    assert!(w[1].starts_with("heos://group/get_groups\r\nheos://player/get_play_state?pid=1\r\n"), "asked together: {}", w[1]);
    assert_eq!(w[2], "heos://browse/browse?sid=1028\r\n");
    // The favourites are not asked again at the next read.
    testing::queue_exchanges(vec![state(json!([])).into_bytes()]);
    assert_eq!(h.read().unwrap()[0].1["grouped"], json!(false));
    assert_eq!(written().len(), 4);
}

#[test]
fn driven() {
    testing::reset();
    testing::queue_exchanges(vec![
        get_players("A1B2C3D4E5F6").into_bytes(),
        line("player/set_volume", "pid=2&level=40", None).into_bytes(),
        line("player/set_mute", "pid=2&state=off", None).into_bytes(),
        line("player/set_play_state", "pid=2&state=play", None).into_bytes(),
        line("player/play_next", "pid=1", None).into_bytes(),
        favorites().into_bytes(),
        line("browse/play_preset", "pid=1&preset=2", None).into_bytes(),
    ]);
    let h = open("10.0.0.30", None);
    let p = |v: Value| v.as_object().unwrap().clone();
    h.act("player2", "media.player", "set", &p(json!({"volume": 40, "muted": false, "playing": true}))).unwrap();
    h.act("player1", "media.player", "next", &State::new()).unwrap();
    h.act("player1", "media.player", "play_favorite", &p(json!({"favorite": "Jazz Radio"}))).unwrap();
    let w = written();
    assert_eq!(
        w[1..],
        [
            "heos://player/set_volume?pid=2&level=40\r\n",
            "heos://player/set_mute?pid=2&state=off\r\n",
            "heos://player/set_play_state?pid=2&state=play\r\n",
            "heos://player/play_next?pid=1\r\n",
            "heos://browse/browse?sid=1028\r\n",
            "heos://browse/play_preset?pid=1&preset=2\r\n",
        ]
    );
    assert_eq!(testing::changed_count(), 3);
    assert!(matches!(h.act("player1", "media.player", "set", &State::new()), Err(Error::Invalid(_))));
    assert!(matches!(h.act("player9", "media.player", "next", &State::new()), Err(Error::Invalid(_))));
}

#[test]
fn playing_together_and_alone() {
    testing::reset();
    let groups = |g: Value| line("group/get_groups", "", Some(g)).into_bytes();
    let together = json!([{"name": "Salon + Cuisine", "gid": 1, "players": [{"name": "Salon", "pid": 1, "role": "leader"}, {"name": "Cuisine", "pid": 2, "role": "member"}]}]);
    testing::queue_exchanges(vec![
        get_players("A1B2C3D4E5F6").into_bytes(),
        groups(json!([])),
        line("group/set_group", "pid=1,2", None).into_bytes(),
        groups(together.clone()),
        line("group/set_group", "pid=1", None).into_bytes(),
        groups(together),
        line("group/set_group", "pid=1", None).into_bytes(),
    ]);
    let h = open("10.0.0.30", None);
    // The kitchen joins the living room: the living room leads.
    h.act("player2", "media.player", "join", &json!({"speaker": "Salon"}).as_object().unwrap().clone()).unwrap();
    // The kitchen leaves: the living room plays alone.
    h.act("player2", "media.player", "leave", &State::new()).unwrap();
    // The leader leaves: the group is undone.
    h.act("player1", "media.player", "leave", &State::new()).unwrap();
    let sets: Vec<String> = written().into_iter().filter(|w| w.contains("set_group")).collect();
    assert_eq!(sets, ["heos://group/set_group?pid=1,2\r\n", "heos://group/set_group?pid=1\r\n", "heos://group/set_group?pid=1\r\n"]);
}

#[test]
fn refusals_and_favourites_without_an_account() {
    testing::reset();
    testing::queue_exchanges(vec![
        get_players("A1B2C3D4E5F6").into_bytes(),
        fail("player/set_volume", "eid=9&text=Parameters not valid").into_bytes(),
        fail("browse/browse", "eid=8&text=User not logged in").into_bytes(),
    ]);
    let h = open("10.0.0.30", None);
    assert!(
        matches!(h.act("player1", "media.player", "set", &json!({"volume": 30}).as_object().unwrap().clone()), Err(Error::Unreachable(e)) if e.contains("Parameters not valid"))
    );
    assert!(matches!(
        h.act("player1", "media.player", "play_favorite", &json!({"favorite": "France Inter"}).as_object().unwrap().clone()),
        Err(Error::Invalid(e)) if e.contains("France Inter")
    ));
    assert_eq!(testing::changed_count(), 0);
}

#[test]
fn found_by_the_network_search() {
    testing::reset();
    testing::queue_exchanges(vec![get_players("A1B2C3D4E5F6").into_bytes(), b"not heos".to_vec()]);
    let f = Heos::identify("10.0.0.31", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref()), ("Denon HEOS · HEOS 3", Some("B1A2C3D4E5F6")), "the one at that address");
    assert!(f.note.unwrap().contains("2 enceintes"));
    assert!(Heos::identify("10.0.0.40", None).is_none());
}

/// Two homes, each with its HEOS system at the same address on its own network: a source never
/// reads the other's players, nor offers them to play with.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    let theirs = line("player/get_players", "", Some(json!([{"name": "Bureau", "pid": 7, "model": "HEOS 1", "version": "1", "ip": "10.0.0.30", "serial": "FFFF"}])));
    testing::queue_exchanges(vec![theirs.into_bytes()]);
    let mine = open("10.0.0.30", Some("A1B2C3D4E5F6"));
    assert!(matches!(mine.describe(), Err(Error::Unreachable(e)) if e.contains("address changed")));
    testing::queue_exchanges(vec![get_players("A1B2C3D4E5F6").into_bytes(), state(json!([])).into_bytes(), fail("browse/browse", "eid=8&text=User not logged in").into_bytes()]);
    let r = mine.read().unwrap();
    let all = Value::Array(r.iter().map(|(_, s)| Value::Object(s.clone())).collect()).to_string();
    assert!(!all.contains("Bureau"));
    assert!(matches!(mine.act("player1", "media.player", "join", &json!({"speaker": "Bureau"}).as_object().unwrap().clone()), Err(Error::Invalid(_))));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["discovery"]["tcp"], json!([PORT]));
}
