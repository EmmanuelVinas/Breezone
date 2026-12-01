use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn speaker(id: i64, name: &str, volume: i64, playing: bool, group: Option<&str>) -> Value {
    let mut state = json!({"playing": playing, "volume": volume, "favorites": ["Radio Jazz", "Calme"], "grouped": group.is_some()});
    if let Some(g) = group {
        state["group"] = json!(g);
    }
    if playing {
        state["title"] = json!("So What");
        state["artist"] = json!("Miles Davis");
        state["source"] = json!("radio");
    }
    json!({"id": id, "kind": "media.player", "type": "speaker", "traits": ["media.player@1"], "name": name, "room_id": null, "available": true, "state": state})
}

/// The Salon plays, the Cuisine is alone, the Terrasse too.
fn home() {
    testing::reset();
    testing::devices(vec![speaker(10, "Salon", 40, true, None), speaker(11, "Cuisine", 20, false, None), speaker(12, "Terrasse", 30, false, None)]);
}

fn p(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn acted() -> Vec<(i64, String, Value)> {
    testing::acted().into_iter().map(|(id, _, action, params)| (id, action, params)).collect()
}

#[test]
fn the_crossfader_shares_the_volume() {
    assert_eq!((Table::gain(0, 0), Table::gain(1, 0)), (1.0, 0.0));
    assert_eq!((Table::gain(0, 50), Table::gain(1, 50)), (1.0, 1.0), "both at full in the middle");
    assert_eq!((Table::gain(0, 75), Table::gain(1, 75)), (0.5, 1.0));
    assert_eq!((Table::gain(0, 100), Table::gain(1, 100)), (0.0, 1.0));
    let mut t = Table::default();
    t.decks[0].zone = vec![10, 11];
    t.decks[0].volume = 60;
    t.decks[1].zone = vec![12];
    t.decks[1].volume = 40;
    t.master = 50;
    assert_eq!(t.volumes(75), vec![(10, 15), (11, 15), (12, 20)]);
}

#[test]
fn a_speaker_plays_on_one_deck_at_most() {
    let mut t = Table::default();
    assert!(t.toggle(0, 10));
    assert!(t.toggle(1, 10), "taken from deck A");
    assert_eq!((t.decks[0].zone.clone(), t.decks[1].zone.clone()), (vec![], vec![10]));
    assert!(!t.toggle(1, 10));
    assert!(t.decks[1].zone.is_empty());
    // What the store keeps comes back as it was, what is missing as it comes.
    t.decks[0].pads[2] = "Tamiser".into();
    assert_eq!(Table::from_json(&t.to_json()), t);
    let old = Table::from_json(&json!({"decks": [{"zone": [1], "pads": ["x"]}], "crossfader": 250}));
    assert_eq!((old.decks[0].pads.len(), old.crossfader, old.decks[1].volume), (PADS, 100, 50));
}

#[test]
fn the_table_reads_what_its_speakers_play() {
    home();
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Cuisine"}))).unwrap();
    table.act("deck_a", "audio.deck", "set_pad", &p(json!({"pad": 1, "name": "Tamiser", "color": "#FFAA00"}))).unwrap();
    let state = testing::check(&table, MANIFEST);
    let a = &state["deck_a"];
    assert_eq!((a["playing"].clone(), a["title"].clone(), a["zone"].clone()), (json!(true), json!("So What"), json!("Salon + Cuisine")));
    assert_eq!(a["favorites"], json!(["Radio Jazz", "Calme"]), "the favourites of its leader");
    assert_eq!(a["speakers"], json!(["Salon", "Cuisine", "Terrasse"]));
    assert_eq!((state["deck_b"]["playing"].clone(), state["deck_b"].get("zone")), (json!(false), None));
    assert_eq!(state["pads_a"]["labels"][0], "Tamiser");
    assert_eq!((state["pads_a"]["colors"][0].clone(), state["pads_a"]["buttons"].clone()), (json!("#ffaa00"), json!(8)));
    assert_eq!(Value::Object(state["table"].clone()), json!({"crossfader": 50, "master": 100, "fade_s": 8}));
    // Emptied: no name, the colour of its deck again.
    table.act("deck_a", "audio.deck", "set_pad", &p(json!({"pad": 1, "name": "", "color": ""}))).unwrap();
    let state = testing::check(&table, MANIFEST);
    assert_eq!((state["pads_a"]["labels"][0].clone(), state["pads_a"]["colors"][0].clone()), (json!(""), json!("")));
}

#[test]
fn a_deck_groups_its_speakers_and_plays() {
    home();
    let table: Ambiance = testing::open(json!({}), None);
    // The Salon plays: the Cuisine joins it as soon as it is added.
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Cuisine"}))).unwrap();
    assert!(acted().contains(&(11, "join".into(), json!({"speaker": "Salon"}))), "{:?}", acted());
    // Each speaker at the deck's volume (50 %, the crossfader in the middle).
    assert!(acted().contains(&(10, "set".into(), json!({"volume": 50}))) && acted().contains(&(11, "set".into(), json!({"volume": 50}))));
    table.act("deck_a", "audio.deck", "set", &p(json!({"playing": false}))).unwrap();
    assert_eq!(acted().last(), Some(&(10, "set".into(), json!({"playing": false}))), "asked of its leader");
    table.act("deck_a", "audio.deck", "play_favorite", &p(json!({"favorite": "Calme"}))).unwrap();
    assert_eq!(acted().last(), Some(&(10, "play_favorite".into(), json!({"favorite": "Calme"}))));
    table.act("deck_a", "audio.deck", "next", &Map::new()).unwrap();
    assert_eq!(acted().last(), Some(&(10, "next".into(), json!({}))));
    // A deck without a speaker says so.
    assert!(matches!(table.act("deck_b", "audio.deck", "set", &p(json!({"playing": true}))), Err(Error::Invalid(m)) if m.contains("no speaker")));
    assert!(table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Grenier"}))).is_err());
    assert!(table.act("deck_a", "audio.deck", "set_pad", &p(json!({"pad": 9, "name": "x"}))).is_err());
    assert!(table.act("deck_a", "audio.deck", "set_pad", &p(json!({"pad": 1, "color": "rouge"}))).is_err());
}

#[test]
fn a_speaker_taken_off_a_deck_leaves_its_group() {
    testing::reset();
    testing::devices(vec![speaker(10, "Salon", 40, true, Some("Cuisine")), speaker(11, "Cuisine", 20, true, Some("Salon"))]);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Cuisine"}))).unwrap();
    assert!(!acted().iter().any(|(_, a, _)| a == "join"), "already together");
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Cuisine"}))).unwrap();
    assert_eq!(acted().last(), Some(&(11, "leave".into(), json!({}))));
}

#[test]
fn the_crossfader_fades_step_by_step() {
    home();
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Terrasse"}))).unwrap();
    table.act("table", "audio.mixer", "set", &p(json!({"fade_s": 2, "master": 80}))).unwrap();
    let before = testing::acted().len();
    table.act("table", "audio.mixer", "fade", &p(json!({"crossfader": 100}))).unwrap();
    let salon: Vec<i64> = testing::acted()[before..].iter().filter(|(id, ..)| *id == 10).map(|(_, _, _, v)| v["volume"].as_i64().unwrap()).collect();
    assert_eq!(salon.first(), Some(&35), "an eighth of the way (56 %): 50 × 0.88 × 0.8: {salon:?}");
    assert_eq!(salon.last(), Some(&0), "deck A silent at the end");
    assert!(salon.windows(2).all(|w| w[1] < w[0]), "always lower: {salon:?}");
    assert_eq!(testing::waited_ms(), 7 * 250, "8 steps over 2 s");
    assert_eq!(Ambiance::table().crossfader, 100);
    // The Terrasse stays at its full share all along (50 % × 80 %): sent once, never changed.
    let terrasse: Vec<Value> = testing::acted()[before..].iter().filter(|(id, ..)| *id == 12).map(|(_, _, _, v)| v.clone()).collect();
    assert_eq!(terrasse, vec![json!({"volume": 40})]);
}

#[test]
fn only_its_own_actions() {
    home();
    let table: Ambiance = testing::open(json!({}), None);
    assert!(matches!(table.act("pads_a", "button", "press", &p(json!({"button": 1}))), Err(Error::Unsupported(_))), "Breezone presses them itself");
    assert!(matches!(table.act("deck_a", "audio.mixer", "set", &Map::new()), Err(Error::Unsupported(_))));
    assert!(matches!(table.act("table", "audio.mixer", "scratch", &Map::new()), Err(Error::Unsupported(_))));
}

#[test]
fn a_deck_seeks_and_sets_the_sound_of_its_speakers() {
    home();
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Cuisine"}))).unwrap();
    table.act("deck_a", "audio.deck", "seek", &p(json!({"position": 90}))).unwrap();
    assert_eq!(acted().last(), Some(&(10, "seek".into(), json!({"position": 90}))), "asked of its leader");
    table.act("deck_a", "audio.deck", "tone", &p(json!({"bass": 3}))).unwrap();
    let tone: Vec<i64> = acted().into_iter().filter(|(_, a, _)| a == "tone").map(|(id, ..)| id).collect();
    assert_eq!(tone, vec![10, 11], "every speaker of the deck");
    assert!(table.act("deck_a", "audio.deck", "tone", &Map::new()).is_err());
    assert!(table.act("deck_b", "audio.deck", "tone", &p(json!({"bass": 1}))).is_err(), "no speaker on deck B");
}

#[test]
fn files_and_the_queue_go_to_the_leader() {
    home();
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    let file = json!({"url": "http://192.168.1.10:8427/media/abc/f.mp3", "title": "Minor Swing"});
    table.act("deck_a", "audio.deck", "play_url", &p(file.clone())).unwrap();
    assert_eq!(acted().last(), Some(&(10, "play_url".into(), file.clone())));
    table.act("deck_a", "audio.deck", "queue_url", &p(file.clone())).unwrap();
    table.act("deck_a", "audio.deck", "play_track", &p(json!({"track": 2}))).unwrap();
    assert_eq!(acted().last(), Some(&(10, "play_track".into(), json!({"track": 2}))));
    for (action, params) in [("remove_track", json!({"track": 2})), ("move_track", json!({"track": 1, "to": 3})), ("clear_queue", json!({}))] {
        table.act("deck_a", "audio.deck", action, &p(params.clone())).unwrap();
        assert_eq!(acted().last(), Some(&(10, action.into(), params)), "{action} goes to the leader");
    }
    assert!(table.act("deck_b", "audio.deck", "play_url", &p(file)).is_err(), "no speaker on deck B");
}
