use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn speaker(id: i64, name: &str, volume: i64, playing: bool, group: Option<&str>) -> Value {
    let mut state = json!({"playing": playing, "volume": volume, "favorites": ["Radio Jazz", "Calme"], "favorite_arts": ["https://cdn.example/jazz.jpg", ""], "favorite_services": ["tunein", "library"], "grouped": group.is_some()});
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
    assert_eq!(t.volumes(75), vec![(10, 0, 15), (11, 0, 15), (12, 1, 20)]);
}

#[test]
fn a_speaker_plays_on_one_deck_at_most() {
    let mut t = Table::default();
    let alone = |_| false;
    assert!(t.toggle(0, 10, alone));
    assert!(t.toggle(1, 10, alone), "taken from deck A");
    assert_eq!((t.decks[0].zone.clone(), t.decks[1].zone.clone()), (vec![], vec![10]));
    assert!(!t.toggle(1, 10, alone));
    assert!(t.decks[1].zone.is_empty());
    // A speaker of several streams plays on both decks, alone on each.
    let browser = |id| id == 50;
    t.toggle(0, 11, browser);
    assert!(t.toggle(0, 50, browser));
    assert!(t.toggle(1, 50, browser));
    assert_eq!((t.decks[0].zone.clone(), t.decks[1].zone.clone()), (vec![50], vec![50]));
    t.toggle(1, 12, browser);
    assert_eq!(t.decks[1].zone, vec![12], "another speaker takes its place");
    t.decks[0].zone.clear();
    t.decks[1].zone.clear();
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
    assert_eq!(a["favorite_arts"], json!(["https://cdn.example/jazz.jpg", ""]));
    assert_eq!(a["favorite_services"], json!(["tunein", "library"]));
    // Without speakers, the favourites of the household all the same.
    assert_eq!(state["deck_b"]["favorites"], json!(["Radio Jazz", "Calme"]));
    assert_eq!(state["pads_a"]["labels"][0], "Tamiser");
    assert_eq!((state["pads_a"]["colors"][0].clone(), state["pads_a"]["buttons"].clone()), (json!("#ffaa00"), json!(8)));
    assert_eq!(Value::Object(state["table"].clone()), json!({"crossfader": 50, "master": 100, "fade_s": 8, "scenarios": [], "scenario_book": "[]"}));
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

fn light(id: i64, name: &str) -> Value {
    json!({"id": id, "kind": "light", "type": "light", "traits": ["light@1"], "name": name, "room_id": null, "available": true, "state": {"on": false}})
}

#[test]
fn a_deck_in_sync_lights_its_lights_in_the_colour_of_its_track() {
    testing::reset();
    // The Salon plays « So What ».
    testing::devices(vec![speaker(10, "Salon", 40, true, None), light(20, "Hue Play droit"), light(21, "Hue Play gauche")]);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    table.act("deck_a", "audio.deck", "toggle_light", &p(json!({"light": "Hue Play droit"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_light", &p(json!({"light": "Hue Play gauche"}))).unwrap();
    // A light follows one deck at most.
    table.act("deck_b", "audio.deck", "toggle_light", &p(json!({"light": "Hue Play droit"}))).unwrap();
    table.act("deck_a", "audio.deck", "toggle_light", &p(json!({"light": "Hue Play droit"}))).unwrap();
    let state = testing::check(&table, MANIFEST);
    assert_eq!(state["deck_a"]["deck_lights"], json!(["Hue Play droit"]));
    assert_eq!(state["deck_b"]["deck_lights"], json!(["Hue Play gauche"]));
    assert_eq!(state["deck_a"]["lights"], json!(["Hue Play droit", "Hue Play gauche"]));
    assert!(testing::acted().iter().all(|(_, t, _, _)| t != "light"), "not in sync: the lights are left alone");

    // In sync: the deck's colour, at its brightness, once.
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"sync": true, "color": "#3366FF", "brightness": 40}))).unwrap();
    let lit = |id: i64| testing::acted().into_iter().filter(|(d, t, _, _)| *d == id && t == "light").map(|(_, _, _, p)| p).collect::<Vec<_>>();
    assert_eq!(lit(20), vec![json!({"on": true, "color": "#3366ff", "brightness": 40, "transition_ms": 1000})]);
    testing::check(&table, MANIFEST);
    assert_eq!(lit(20).len(), 1, "set again only when it changes");
    assert!(lit(21).is_empty(), "deck B does not play");

    // The TV through the Salon: no music of the deck, the lights are left as they are.
    let mut tv = speaker(10, "Salon", 40, true, None);
    tv["state"]["source"] = json!("tv");
    testing::devices(vec![tv, light(20, "Hue Play droit"), light(21, "Hue Play gauche")]);
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"color": "#00ff00"}))).unwrap();
    testing::check(&table, MANIFEST);
    assert_eq!(lit(20).len(), 1, "the TV plays: nothing sent");
    testing::devices(vec![speaker(10, "Salon", 40, true, None), light(20, "Hue Play droit"), light(21, "Hue Play gauche")]);
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"color": "#3366ff"}))).unwrap();

    // The colour of the track playing wins over the deck's.
    table.act("deck_a", "audio.deck", "set_track_color", &p(json!({"title": "So What", "color": "#ff0000"}))).unwrap();
    assert_eq!(lit(20).last(), Some(&json!({"on": true, "color": "#ff0000", "brightness": 40, "transition_ms": 1000})));
    table.act("deck_a", "audio.deck", "set_track_color", &p(json!({"title": "So What", "color": ""}))).unwrap();
    assert_eq!(lit(20).last().unwrap()["color"], "#3366ff", "back to the deck's");
    assert!(table.act("deck_a", "audio.deck", "set_lights", &p(json!({"color": "bleu"}))).is_err());
    assert!(table.act("deck_a", "audio.deck", "toggle_light", &p(json!({"light": "Lustre"}))).is_err());
    // A speaker is not a light, nor a light a speaker.
    assert_eq!(testing::check(&table, MANIFEST)["deck_a"]["speakers"], json!(["Salon"]));
}

fn playing_file(id: i64, position: i64) -> Value {
    let mut s = speaker(id, "Salon", 40, true, None);
    s["state"]["source"] = json!("music");
    s["state"]["track_url"] = json!("http://192.168.1.10:8427/media/abc/f00.mp3");
    s["state"]["track_position"] = json!(position);
    s
}

#[test]
fn the_effects_bring_the_colour_to_life() {
    testing::reset();
    testing::devices(vec![playing_file(10, 0), light(20, "Hue Play droit")]);
    testing::set_now(1_000_005);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    table.act("deck_a", "audio.deck", "toggle_light", &p(json!({"light": "Hue Play droit"}))).unwrap();
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"sync": true, "color": "#ff0000", "brightness": 80, "effect": "breathe", "speed": "fast"}))).unwrap();
    let last = || testing::acted().into_iter().filter(|(_, t, _, _)| t == "light").map(|(_, _, _, p)| p).next_back().unwrap();
    // Breathing, fast: full, then a quarter, every 3 s, fading all along.
    assert_eq!((last()["brightness"].clone(), last()["transition_ms"].clone()), (json!(20), json!(3000)), "1 000 005 / 3 is odd: low");
    testing::set_now(1_000_008);
    testing::check(&table, MANIFEST);
    assert_eq!(last()["brightness"], 80);
    // Shades: the hue sways around red.
    testing::set_now(1_000_011);
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"effect": "cycle"}))).unwrap();
    assert_ne!(last()["color"], "#ff0000", "step 333 337 swayed");
    assert_eq!(shift_hue("#ff0000", 0.0), "#ff0000");
    assert_eq!(shift_hue("#ff0000", 120.0), "#00ff00");
    // With the music: no profile yet (being worked out) → it breathes.
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"effect": "beat", "speed": "medium"}))).unwrap();
    assert_eq!(last()["transition_ms"], 6000);
    // Its profile: quiet for 10 s, then loud.
    let mut profile = vec![10u8; 100];
    profile.extend(vec![250u8; 100]);
    testing::profile("http://192.168.1.10:8427/media/abc/f00.mp3", profile);
    testing::check(&table, MANIFEST);
    assert_eq!((last()["brightness"].clone(), last()["transition_ms"].clone()), (json!(20), json!(800)), "quiet at 0 s");
    // 12 s later, the speaker still says 0 s: the song is at 12 s, loud.
    testing::set_now(1_000_023);
    testing::check(&table, MANIFEST);
    assert_eq!(last()["brightness"], 75, "loud: nearly all of it, by steps of 5");
    assert!(table.act("deck_a", "audio.deck", "set_lights", &p(json!({"effect": "strobe"}))).is_err());
    assert_eq!(level_at(&[0, 255], 0.0), Some(1.0));
    assert_eq!(level_at(&[0, 255], 5.0), None, "past its end");
}

fn basque() -> Value {
    json!({"name": "Soirée basque", "steps": [
        {"deck": "a", "songs": [{"url": "/media/folder/s1/ambiance/a.mp3", "title": "Lapitxuri"}], "color": "#3366ff", "effect": "fixed", "fade_s": 10, "next": "after", "after_s": 60},
        {"deck": "b", "favorite": "Calme", "color": "#ff0000", "effect": "beat", "fade_s": 0, "next": "end"},
        {"deck": "both", "favorite": "Radio Jazz", "color": "#00ff00", "effect": "cycle", "next": "manual"}
    ]})
}

#[test]
fn a_scenario_plays_its_steps_one_after_the_other() {
    testing::reset();
    testing::devices(vec![speaker(10, "Salon", 40, false, None), speaker(12, "Terrasse", 30, false, None), light(20, "Hue Play droit")]);
    testing::set_now(2_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Terrasse"}))).unwrap();
    let save = |v: Value| table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": v.to_string()})));
    save(basque()).unwrap();
    assert!(save(json!({"name": "Vide", "steps": []})).is_err(), "a step at least");
    assert!(save(json!({"name": "x", "steps": [{"deck": "c", "favorite": "Calme", "color": "#ffffff"}]})).is_err());
    assert!(save(json!({"name": "x", "steps": [{"deck": "a", "color": "#ffffff"}]})).is_err(), "something to play");
    let state = testing::check(&table, MANIFEST);
    assert_eq!(state["table"]["scenarios"], json!(["Soirée basque"]));
    assert!(state["table"].get("scenario").is_none());

    // Step 1 on deck A: its song plays, its lights take the step's look, the crossfader goes to A.
    table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Soirée basque"}))).unwrap();
    assert!(acted().iter().any(|(id, a, p)| *id == 10 && a == "play_url" && p["title"] == "Lapitxuri"));
    testing::set_now(2_000_005);
    let state = testing::check(&table, MANIFEST);
    assert_eq!(
        (state["table"]["scenario"].clone(), state["table"]["scenario_step"].clone(), state["table"]["scenario_steps"].clone()),
        (json!("Soirée basque"), json!(1), json!(3))
    );
    assert_eq!(state["table"]["crossfader"], 25, "halfway of a 10 s fade from the middle to A");
    assert_eq!(state["table"]["scenario_next_in"], 55);
    assert_eq!((state["deck_a"]["sync"].clone(), state["deck_a"]["light_color"].clone()), (json!(true), json!("#3366ff")));

    // After 60 s: step 2, on deck B, its favourite, at once on B.
    testing::set_now(2_000_060);
    let state = testing::check(&table, MANIFEST);
    assert_eq!(state["table"]["scenario_step"], 2);
    assert!(acted().iter().any(|(id, a, p)| *id == 12 && a == "play_favorite" && p["favorite"] == "Calme"));
    assert_eq!(testing::check(&table, MANIFEST)["table"]["crossfader"], 100);
    assert_eq!(state["deck_b"]["light_effect"], "beat");

    // It ends with its track: the title heard once settled, then another one.
    testing::devices(vec![speaker(10, "Salon", 40, false, None), speaker(12, "Terrasse", 30, true, None), light(20, "Hue Play droit")]);
    testing::set_now(2_000_070);
    assert_eq!(testing::check(&table, MANIFEST)["table"]["scenario_step"], 2, "« So What » heard");
    let mut other = speaker(12, "Terrasse", 30, true, None);
    other["state"]["title"] = json!("Blue in Green");
    testing::devices(vec![speaker(10, "Salon", 40, false, None), other, light(20, "Hue Play droit")]);
    testing::set_now(2_000_090);
    let state = testing::check(&table, MANIFEST);
    assert_eq!(state["table"]["scenario_step"], 3, "the track changed");
    assert!(state["table"].get("scenario_next_in").is_none(), "by hand");

    // By hand: back, on, and past the last step it ends; the music goes on.
    table.act("table", "audio.mixer", "scenario_previous", &p(json!({}))).unwrap();
    assert_eq!(testing::check(&table, MANIFEST)["table"]["scenario_step"], 2);
    table.act("table", "audio.mixer", "scenario_next", &p(json!({}))).unwrap();
    table.act("table", "audio.mixer", "scenario_next", &p(json!({}))).unwrap();
    assert!(testing::check(&table, MANIFEST)["table"].get("scenario").is_none());
    table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Soirée basque", "step": 3}))).unwrap();
    table.act("table", "audio.mixer", "stop_scenario", &p(json!({}))).unwrap();
    assert!(testing::check(&table, MANIFEST)["table"].get("scenario").is_none());
    assert!(table.act("table", "audio.mixer", "scenario_next", &p(json!({}))).is_err(), "none plays");

    // Renamed, then deleted.
    let mut renamed = basque();
    renamed["name"] = json!("Fêtes");
    table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": renamed.to_string(), "previous": "Soirée basque"}))).unwrap();
    assert_eq!(testing::check(&table, MANIFEST)["table"]["scenarios"], json!(["Fêtes"]));
    table.act("table", "audio.mixer", "delete_scenario", &p(json!({"scenario": "Fêtes"}))).unwrap();
    assert!(table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Fêtes"}))).is_err());
}

#[test]
fn a_step_may_keep_the_other_deck_heard() {
    testing::reset();
    testing::devices(vec![speaker(10, "Salon", 40, false, None), speaker(12, "Terrasse", 30, false, None)]);
    testing::set_now(2_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Terrasse"}))).unwrap();
    let mix = json!({"name": "Mix", "steps": [
        {"deck": "a", "favorite": "Disco", "color": "#ff0000", "fade_s": 0, "next": "after", "after_s": 20},
        {"deck": "b", "favorite": "House", "color": "#0000ff", "fade_s": 10, "crossfader": 50, "next": "manual"},
        {"deck": "a", "favorite": "Funk", "color": "#00ff00", "crossfader": 140, "next": "manual"}
    ]});
    table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": mix.to_string()}))).unwrap();
    let book: Value = breezone_module_sdk::serde_json::from_str(testing::check(&table, MANIFEST)["table"]["scenario_book"].as_str().unwrap()).unwrap();
    assert_eq!(
        (book[0]["steps"][0]["crossfader"].clone(), book[0]["steps"][1]["crossfader"].clone(), book[0]["steps"][2]["crossfader"].clone()),
        (Value::Null, json!(50), json!(100)),
        "none by default, kept between 0 and 100"
    );

    table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Mix"}))).unwrap();
    assert_eq!(testing::check(&table, MANIFEST)["table"]["crossfader"], 0);
    testing::set_now(2_000_020);
    testing::check(&table, MANIFEST);
    testing::set_now(2_000_030);
    let state = testing::check(&table, MANIFEST);
    assert_eq!(state["table"]["scenario_step"], 2);
    assert_eq!(state["table"]["crossfader"], 50, "B plays and A is still heard");
    assert_eq!(Table::gain(0, 50), 1.0);
    assert_eq!(Table::gain(1, 50), 1.0);
}

/// A browser that plays two streams: deck A on the first, B on the second.
fn browser(a: Value, b: Value) -> Value {
    json!({"id": 50, "kind": "media.player", "type": "speaker", "traits": ["media.player@1"], "name": "Navigateur · Mac", "room_id": null, "available": true,
        "state": {"playing": true, "volume": 0, "streams": 2, "stream_states": [a, b]}})
}

#[test]
fn both_decks_play_on_a_speaker_of_two_streams() {
    testing::reset();
    testing::devices(vec![browser(json!({"playing": true, "volume": 40, "title": "Celebration"}), json!({"playing": false, "volume": 0, "title": "One More Time"}))]);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    let state = testing::check(&table, MANIFEST);
    assert_eq!((state["deck_a"]["title"].clone(), state["deck_a"]["playing"].clone()), (json!("Celebration"), json!(true)), "deck A hears stream 0");
    assert_eq!((state["deck_b"]["title"].clone(), state["deck_b"]["playing"].clone()), (json!("One More Time"), json!(false)), "deck B hears stream 1");
    assert_eq!(state["deck_b"]["zone_speakers"], json!(["Navigateur · Mac"]));

    table.act("deck_b", "audio.deck", "play_url", &p(json!({"url": "/media/folder/x/omt.m4a", "title": "One More Time"}))).unwrap();
    table.act("table", "audio.mixer", "set", &p(json!({"crossfader": 50}))).unwrap();
    let mine = acted();
    assert!(mine.iter().any(|(id, a, p)| *id == 50 && a == "play_url" && p["stream"] == 1), "{mine:?}");
    assert!(mine.iter().any(|(id, a, p)| *id == 50 && a == "set" && p["stream"] == 1 && p["volume"] == 50), "B's stream at its volume: {mine:?}");
    assert!(!mine.iter().any(|(_, a, _)| a == "join" || a == "leave"), "never grouped");
}

fn area(id: i64, name: &str, lamps: &[&str]) -> Value {
    json!({"id": id, "kind": "light.show", "type": "light", "traits": ["light.show@1"], "name": name, "room_id": null, "available": true, "state": {"lights": lamps, "linked": true, "streaming": false}})
}

#[test]
fn a_deck_streams_to_a_real_time_area_and_leaves_its_lamps_alone() {
    testing::reset();
    testing::devices(vec![playing_file(10, 30), light(20, "Hue Play droit"), light(21, "Lampe"), area(30, "Coin télé", &["Hue Play droit"])]);
    testing::set_now(2_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    for light in ["Coin télé", "Hue Play droit", "Lampe"] {
        table.act("deck_a", "audio.deck", "toggle_light", &p(json!({"light": light}))).unwrap();
    }
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"sync": true, "color": "#ff0000", "brightness": 80, "effect": "beat", "speed": "fast", "offset_ms": 120}))).unwrap();
    let to = |id: i64| testing::acted().into_iter().filter(|(d, _, _, _)| *d == id).map(|(_, t, a, p)| (t, a, p)).collect::<Vec<_>>();
    let shows = to(30);
    assert_eq!(shows.len(), 1, "{shows:?}");
    let (t, a, params) = &shows[0];
    assert_eq!((t.as_str(), a.as_str()), ("light.show", "show"));
    assert_eq!(
        (params["color"].clone(), params["effect"].clone(), params["speed"].clone(), params["offset_ms"].clone()),
        (json!("#ff0000"), json!("beat"), json!("fast"), json!(120))
    );
    assert_eq!((params["url"].clone(), params["position_ms"].clone()), (json!("http://192.168.1.10:8427/media/abc/f00.mp3"), json!(30_500)));
    assert!(to(20).is_empty(), "the lamp of the area streams: no other command");
    assert_eq!(to(21).len(), 1, "a lamp of no area is driven once a second");
    assert_eq!(testing::check(&table, MANIFEST)["deck_a"]["light_offset"], 120);

    // The song goes on as the area expects: nothing told again; a seek tells it again.
    testing::set_now(2_000_005);
    testing::devices(vec![playing_file(10, 35), light(20, "Hue Play droit"), light(21, "Lampe"), area(30, "Coin télé", &["Hue Play droit"])]);
    testing::check(&table, MANIFEST);
    assert_eq!(to(30).len(), 1, "where the area thinks the song is");
    testing::devices(vec![playing_file(10, 120), light(20, "Hue Play droit"), light(21, "Lampe"), area(30, "Coin télé", &["Hue Play droit"])]);
    testing::check(&table, MANIFEST);
    assert_eq!(to(30).last().unwrap().2["position_ms"], 120_500, "after a seek");

    // Out of sync: the area stops.
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"sync": false}))).unwrap();
    assert_eq!(to(30).last().map(|(_, a, _)| a.clone()), Some("stop".to_string()));
}

fn song(title: &str) -> Value {
    json!({"url": format!("/media/folder/x/{title}.m4a"), "title": title})
}

#[test]
fn a_dj_scenario_starts_the_next_track_on_the_point_of_the_one_playing() {
    testing::reset();
    let idle = || json!({"playing": false, "volume": 0, "title": null});
    testing::devices(vec![browser(idle(), idle())]);
    testing::set_now(1_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    let v = json!({"name": "Mix", "steps": [
        {"deck": "a", "songs": [song("uptown")], "color": "#ff0000", "fade_s": 0, "next": "at", "start_s": 1.314, "at_s": 60.8, "rate": 104},
        {"deck": "b", "songs": [song("celebration"), song("encore")], "color": "#00ff00", "fade_s": 4, "next": "manual", "start_s": 32.9, "volume": 70},
    ]});
    table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": v.to_string()}))).unwrap();
    let book: Value = breezone_module_sdk::serde_json::from_str(testing::check(&table, MANIFEST)["table"]["scenario_book"].as_str().unwrap()).unwrap();
    assert_eq!((book[0]["steps"][0]["start_s"].clone(), book[0]["steps"][0]["at_s"].clone(), book[0]["steps"][0]["rate"].clone()), (json!(1.314), json!(60.8), json!(104)));

    table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Mix"}))).unwrap();
    let first = acted().into_iter().find(|(_, a, p)| a == "play_url" && p["title"] == "uptown").unwrap();
    assert_eq!((first.2["start_ms"].clone(), first.2["rate"].clone(), first.2["stream"].clone()), (json!(1314), json!(104), json!(0)));

    // Once the crossfade is over, the next track is sent ahead, to start on the point of A.
    testing::set_now(1_000_002);
    let a = |ms: i64, at: i64| json!({"playing": true, "volume": 100, "title": "uptown", "track_position_ms": ms, "track_position_at": at, "rate": 104});
    testing::devices(vec![browser(a(3000, 1_000_002_000), idle())]);
    testing::check(&table, MANIFEST);
    let ahead: Vec<Value> = acted().into_iter().filter(|(_, a, p)| a == "play_url" && p["title"] == "celebration").map(|(_, _, p)| p).collect();
    assert_eq!(ahead.len(), 1, "sent once");
    assert_eq!(
        (ahead[0]["stream"].clone(), ahead[0]["sync_stream"].clone(), ahead[0]["sync_at_ms"].clone(), ahead[0]["start_ms"].clone()),
        (json!(1), json!(0), json!(60_800), json!(32_900))
    );
    assert_eq!(
        (ahead[0]["fade_ms"].clone(), ahead[0]["volume"].clone(), ahead[0]["other_volume"].clone()),
        (json!(4000), json!(70), json!(0)),
        "faded by the browser, to the step's volume"
    );
    let state = testing::check(&table, MANIFEST);
    assert_eq!((state["table"]["scenario_step"].clone(), state["table"]["scenario_next_in"].clone()), (json!(1), json!(57)), "57.8 s to the point");

    // B started on the point: the next step is there, its track not sent again, the rest queued.
    testing::set_now(1_000_060);
    let before = testing::acted().len();
    // Told playing while it still waits on its start point: not yet there.
    testing::set_now(1_000_030);
    testing::devices(vec![browser(
        a(31_000, 1_000_030_000),
        json!({"playing": true, "volume": 0, "title": "celebration", "track_position_ms": 32_900, "track_position_at": 1_000_030_000}),
    )]);
    assert_eq!(testing::check(&table, MANIFEST)["table"]["scenario_step"], 1, "waiting is not playing");
    testing::set_now(1_000_060);
    testing::devices(vec![browser(
        a(60_900, 1_000_060_000),
        json!({"playing": true, "volume": 0, "title": "celebration", "track_position_ms": 33_200, "track_position_at": 1_000_060_000}),
    )]);
    let state = testing::check(&table, MANIFEST);
    assert_eq!(state["table"]["scenario_step"], 2);
    let then: Vec<(i64, String, Value)> = acted()[before..].to_vec();
    assert!(!then.iter().any(|(_, a, p)| a == "play_url" && p["title"] == "celebration"), "{then:?}");
    assert!(then.iter().any(|(_, a, p)| a == "queue_url" && p["title"] == "encore" && p["stream"] == 1), "{then:?}");
    assert_eq!(state["table"]["crossfader"], 100, "already on B, not faded again");

    // Stopped: the decks pause too.
    table.act("table", "audio.mixer", "stop_scenario", &p(json!({}))).unwrap();
    let paused: Vec<Value> = acted().into_iter().rev().take(2).filter(|(_, a, p)| a == "set" && p["playing"] == false).map(|(_, _, p)| p["stream"].clone()).collect();
    assert_eq!(paused.len(), 2, "both streams");
    assert!(testing::check(&table, MANIFEST)["table"].get("scenario").is_none());
}

#[test]
fn a_track_sent_ahead_that_does_not_start_is_played_again() {
    testing::reset();
    let idle = || json!({"playing": false, "volume": 0, "title": null});
    testing::devices(vec![browser(idle(), idle())]);
    testing::set_now(1_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    let v = json!({"name": "Mix", "steps": [
        {"deck": "a", "songs": [song("uptown")], "color": "#ff0000", "fade_s": 0, "next": "at", "at_s": 20},
        {"deck": "b", "songs": [song("celebration")], "color": "#00ff00", "next": "manual"},
    ]});
    table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": v.to_string()}))).unwrap();
    table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Mix"}))).unwrap();
    let a = |ms: i64, at: i64| json!({"playing": true, "volume": 100, "title": "uptown", "track_position_ms": ms, "track_position_at": at});
    testing::set_now(1_000_002);
    testing::devices(vec![browser(a(2000, 1_000_002_000), idle())]);
    testing::check(&table, MANIFEST);
    testing::set_now(1_000_024);
    testing::devices(vec![browser(a(24_000, 1_000_024_000), idle())]);
    let state = testing::check(&table, MANIFEST);
    assert_eq!(state["table"]["scenario_step"], 2);
    let sent = acted().into_iter().filter(|(_, a, p)| a == "play_url" && p["title"] == "celebration").count();
    assert_eq!(sent, 2, "ahead, then again");
}

#[test]
fn a_scenario_paused_holds_its_decks_and_its_steps() {
    testing::reset();
    let idle = || json!({"playing": false, "volume": 0, "title": null});
    testing::devices(vec![browser(idle(), idle())]);
    testing::set_now(1_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    let v = json!({"name": "Mix", "steps": [
        {"deck": "a", "songs": [song("uptown")], "color": "#ff0000", "fade_s": 0, "next": "at", "at_s": 60},
        {"deck": "b", "songs": [song("celebration")], "color": "#00ff00", "next": "manual"},
    ]});
    table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": v.to_string()}))).unwrap();
    table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Mix"}))).unwrap();
    let a =
        |playing: bool, ms: i64, at: i64| json!({"playing": playing, "volume": 100, "title": "uptown", "track_position_ms": ms, "track_position_at": at, "track_duration": 270});
    testing::set_now(1_000_010);
    testing::devices(vec![browser(a(true, 10_000, 1_000_010_000), idle())]);
    testing::check(&table, MANIFEST);

    // Deck A paused by hand: the scenario pauses, both streams with it, the step stays.
    table.act("deck_a", "audio.deck", "set", &p(json!({"playing": false}))).unwrap();
    let paused: Vec<Value> = acted().into_iter().rev().take(2).filter(|(_, a, p)| a == "set" && p["playing"] == false).map(|(_, _, p)| p["stream"].clone()).collect();
    assert_eq!(paused.len(), 2, "both streams");
    testing::set_now(1_000_100);
    testing::devices(vec![browser(a(false, 10_000, 1_000_010_000), idle())]);
    let state = testing::check(&table, MANIFEST);
    assert_eq!((state["table"]["scenario_step"].clone(), state["table"]["scenario_paused"].clone()), (json!(1), json!(true)));

    // Played again from the bar: A plays on, still at step 1.
    table.act("table", "audio.mixer", "resume_scenario", &p(json!({}))).unwrap();
    let (_, _, last) = acted().into_iter().last().unwrap();
    assert_eq!((last["playing"].clone(), last["stream"].clone()), (json!(true), json!(0)));
    // The speaker has not told it plays yet: no pause again.
    testing::set_now(1_000_101);
    let state = testing::check(&table, MANIFEST);
    assert_eq!(state["table"]["scenario_paused"], false, "a moment to tell it");
    testing::devices(vec![browser(a(true, 10_000, 1_000_100_000), idle())]);
    let state = testing::check(&table, MANIFEST);
    assert_eq!((state["table"]["scenario_step"].clone(), state["table"]["scenario_paused"].clone()), (json!(1), json!(false)));

    // Paused from elsewhere (the speaker itself), before the point: paused too, not moved on.
    testing::set_now(1_000_120);
    testing::devices(vec![browser(a(false, 30_000, 1_000_120_000), idle())]);
    let state = testing::check(&table, MANIFEST);
    assert_eq!((state["table"]["scenario_step"].clone(), state["table"]["scenario_paused"].clone()), (json!(1), json!(true)));
}

#[test]
fn a_pause_just_after_the_track_sent_ahead_came_in_resumes_on_its_step() {
    testing::reset();
    let idle = || json!({"playing": false, "volume": 0, "title": null});
    testing::devices(vec![browser(idle(), idle())]);
    testing::set_now(1_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    let v = json!({"name": "Mix", "steps": [
        {"deck": "a", "songs": [song("uptown")], "color": "#ff0000", "fade_s": 0, "next": "at", "at_s": 20},
        {"deck": "b", "songs": [song("celebration")], "color": "#00ff00", "fade_s": 4, "next": "manual", "start_s": 10},
    ]});
    table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": v.to_string()}))).unwrap();
    table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Mix"}))).unwrap();
    let a = |ms: i64, at: i64| json!({"playing": true, "volume": 100, "title": "uptown", "track_position_ms": ms, "track_position_at": at});
    testing::set_now(1_000_002);
    testing::devices(vec![browser(a(2000, 1_000_002_000), idle())]);
    testing::check(&table, MANIFEST);
    // B came in on the point, the table not read since: paused now, it is on step 2.
    testing::set_now(1_000_021);
    let b = json!({"playing": true, "volume": 50, "title": "celebration", "track_position_ms": 11_000, "track_position_at": 1_000_021_000});
    testing::devices(vec![browser(a(21_000, 1_000_021_000), b)]);
    table.act("table", "audio.mixer", "pause_scenario", &p(json!({}))).unwrap();
    let state = testing::check(&table, MANIFEST);
    assert_eq!((state["table"]["scenario_step"].clone(), state["table"]["scenario_paused"].clone()), (json!(2), json!(true)));
    let sent = acted().into_iter().filter(|(_, a, p)| a == "play_url" && p["title"] == "celebration").count();
    assert_eq!(sent, 1, "not played again");
}

#[test]
fn the_lights_of_one_deck_follow_the_mix_when_the_other_has_none() {
    testing::reset();
    let playing = |title: &str| json!({"playing": true, "volume": 50, "title": title});
    testing::devices(vec![browser(playing("a"), playing("b")), area(30, "Coin télé", &["Hue Play droit"])]);
    testing::set_now(2_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    for deck in ["deck_a", "deck_b"] {
        table.act(deck, "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    }
    table.act("deck_b", "audio.deck", "toggle_light", &p(json!({"light": "Coin télé"}))).unwrap();
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"sync": true, "color": "#ff0000", "effect": "beat"}))).unwrap();
    table.act("deck_b", "audio.deck", "set_lights", &p(json!({"sync": true, "color": "#0000ff", "effect": "breathe"}))).unwrap();
    let shows = || testing::acted().into_iter().filter(|(d, _, _, _)| *d == 30).map(|(_, _, a, p)| (a, p["color"].clone(), p["effect"].clone())).collect::<Vec<_>>();
    table.act("table", "audio.mixer", "set", &p(json!({"crossfader": 10}))).unwrap();
    testing::check(&table, MANIFEST);
    assert_eq!(shows().last().cloned(), Some(("show".to_string(), json!("#ff0000"), json!("beat"))), "A heard: {:?}", shows());
    table.act("table", "audio.mixer", "set", &p(json!({"crossfader": 90}))).unwrap();
    let before = shows().len();
    testing::check(&table, MANIFEST);
    assert_eq!(shows()[before..].to_vec(), vec![("show".to_string(), json!("#0000ff"), json!("breathe"))], "B heard, never stopped");
}

#[test]
fn a_step_mixes_its_colours_over_the_lights() {
    testing::reset();
    testing::devices(vec![playing_file(10, 30), light(20, "Gauche"), light(21, "Droite"), area(30, "Coin télé", &["Télé"])]);
    testing::set_now(3_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    for light in ["Gauche", "Droite", "Coin télé"] {
        table.act("deck_a", "audio.deck", "toggle_light", &p(json!({"light": light}))).unwrap();
    }
    let v = json!({"name": "Duo", "steps": [{"deck": "a", "favorite": "Radio", "color": "#FF0000", "colors": ["#0000ff"], "effect": "fixed"}]});
    table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": v.to_string()}))).unwrap();
    let bad = json!({"name": "Trop", "steps": [{"deck": "a", "favorite": "Radio", "color": "#ff0000", "colors": ["#000001", "#000002", "#000003", "#000004"]}]});
    assert!(table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": bad.to_string()}))).is_err(), "four more colours");
    table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Duo"}))).unwrap();
    testing::check(&table, MANIFEST);
    let last = |id: i64| testing::acted().into_iter().rev().find(|(d, _, _, _)| *d == id).map(|(_, _, _, p)| p).unwrap();
    assert_eq!((last(20)["color"].clone(), last(21)["color"].clone()), (json!("#ff0000"), json!("#0000ff")), "one each");
    assert_eq!(last(30)["colors"], json!(["#0000ff"]), "the area mixes them too");
    // A colour chosen by hand is one colour again.
    table.act("deck_a", "audio.deck", "set_lights", &p(json!({"color": "#00ff00"}))).unwrap();
    testing::check(&table, MANIFEST);
    assert_eq!((last(20)["color"].clone(), last(21)["color"].clone()), (json!("#00ff00"), json!("#00ff00")));
}

#[test]
fn a_deck_tells_which_titles_are_videos() {
    testing::reset();
    let mut s = playing_file(10, 0);
    s["state"]["queue"] = json!(["Windows 95 Launch", "So What"]);
    s["state"]["queue_kinds"] = json!(["video", "audio"]);
    testing::devices(vec![s]);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Salon"}))).unwrap();
    assert_eq!(testing::check(&table, MANIFEST)["deck_a"]["queue_kinds"], json!(["video", "audio"]));
}

#[test]
fn a_scenario_run_again_waits_for_its_point_not_where_the_last_run_ended() {
    testing::reset();
    let idle = || json!({"playing": false, "volume": 0, "title": null});
    // Deck A still tells where the last run left the video: past the point.
    let ended = json!({"playing": false, "volume": 30, "title": "video", "track_position_ms": 24_474, "track_position_at": 999_000_000, "track_duration": 24});
    testing::devices(vec![browser(ended.clone(), idle())]);
    testing::set_now(1_000_000);
    let table: Ambiance = testing::open(json!({}), None);
    table.act("deck_a", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    table.act("deck_b", "audio.deck", "toggle_speaker", &p(json!({"speaker": "Navigateur · Mac"}))).unwrap();
    let v = json!({"name": "Mix", "steps": [
        {"deck": "a", "songs": [song("video")], "color": "#ff0000", "fade_s": 2, "next": "at", "at_s": 19.88},
        {"deck": "b", "songs": [song("uptown")], "color": "#00ff00", "fade_s": 4, "next": "manual"},
    ]});
    table.act("table", "audio.mixer", "save_scenario", &p(json!({"definition": v.to_string()}))).unwrap();
    table.act("table", "audio.mixer", "run_scenario", &p(json!({"scenario": "Mix"}))).unwrap();
    testing::set_now(1_000_001);
    assert_eq!(testing::check(&table, MANIFEST)["table"]["scenario_step"], 1, "not where the last run ended");
    // Told again since the step began: before its point, then past it.
    let at = |ms: i64, now: i64| json!({"playing": true, "volume": 30, "title": "video", "track_position_ms": ms, "track_position_at": now * 1000, "track_duration": 24});
    testing::set_now(1_000_010);
    testing::devices(vec![browser(at(9_000, 1_000_010), idle())]);
    assert_eq!(testing::check(&table, MANIFEST)["table"]["scenario_step"], 1);
    testing::set_now(1_000_025);
    testing::devices(vec![browser(at(24_000, 1_000_025), idle())]);
    assert_eq!(testing::check(&table, MANIFEST)["table"]["scenario_step"], 2, "past its point");
}
