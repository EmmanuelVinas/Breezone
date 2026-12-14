//! A table of ambience: two decks (`audio.deck@1`) each playing on its own speakers, a table
//! (`audio.mixer@1`) whose crossfader lowers one deck's speakers while it raises the other's, and
//! eight pads per deck (`button@1`) the automations listen to.
//!
//! The speakers belong to other modules (Sonos…): the table reads and drives them through Breezone
//! (`host::devices`, `host::act`, `permissions.devices: ["speaker"]`). A speaker plays one stream,
//! so a deck plays on its speakers only, grouped behind the first of them (its leader); the volume
//! of each is the deck's volume, times the crossfader's share of that deck, times the main volume.
//! A speaker that plays several streams at once (`streams`, a browser) may play both decks, each on
//! its own stream (deck A on stream 0, B on 1); it plays alone on a deck, never grouped.
//! What the table keeps (the speakers of each deck, the volumes, the names of the pads) is in its
//! store.
//!
//! A deck also drives the lights chosen for it (`permissions.devices: ["light"]`; a light follows one
//! deck at most): in sync, while the deck plays, they take the colour of the track playing, or else
//! the deck's, at its brightness, brought to life by its effect: fixed, breathing (the brightness
//! rises and falls), shades (the hue sways around the colour) or with the music (the brightness
//! follows how loud the song is where it plays, from its profile: songs Breezone serves only, the
//! others breathe). A command is sent only when what the lights should show changed, with a fade.
//!
//! An entertainment area (`light.show@1`, a Hue one) taken by a deck streams in real time instead:
//! the deck tells it what to show (colour, brightness, effect, the song and where it is), the
//! module of the area works out 25 frames a second, and the lamps of the area take no other
//! command meanwhile. Told to the millisecond where its song is (a browser), it follows it as
//! closely.
//!
//! The lights follow the mix: those of a deck show the other deck when that one has none of its
//! own and is the one heard (playing alone, or the crossfader on its side).

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Map, Result, State, Value};
pub mod scenario;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

/// The pads of a deck.
pub const PADS: usize = 8;
/// The colour of a pad nobody named.
const NO_COLOR: &str = "";
/// The colour of a deck's lights until one is chosen: a warm white.
pub const LIGHT_COLOR: &str = "#ffb46b";

/// What the store keeps of a deck.
#[derive(Debug, Clone, PartialEq)]
pub struct Deck {
    /// The ids of its speakers (Breezone's), the leader first.
    pub zone: Vec<i64>,
    pub volume: i64,
    pub pads: Vec<String>,
    pub colors: Vec<String>,
    /// The ids of its lights (Breezone's).
    pub lights: Vec<i64>,
    /// Its lights follow what it plays.
    pub sync: bool,
    pub light_color: String,
    /// Other colours, mixed over its lights with the first (a scenario's step gives them).
    pub light_colors: Vec<String>,
    pub light_brightness: i64,
    /// The colour of a track, by its title.
    pub track_colors: BTreeMap<String, String>,
    /// "fixed" | "breathe" | "cycle" | "beat"
    pub light_effect: String,
    /// "slow" | "medium" | "fast"
    pub light_speed: String,
    /// The lights of a real-time area wait that long after the sound (the speaker plays a little
    /// late), in milliseconds: -1000 to 1000.
    pub light_offset_ms: i64,
}

/// The most other colours a deck's lights mix with the first.
pub const MAX_COLORS: usize = 3;

pub const EFFECTS: [&str; 4] = ["fixed", "breathe", "cycle", "beat"];
pub const SPEEDS: [&str; 3] = ["slow", "medium", "fast"];

/// Seconds between two changes of an effect at a speed.
pub fn period(speed: &str) -> i64 {
    match speed {
        "slow" => 12,
        "fast" => 3,
        _ => 6,
    }
}

impl Default for Deck {
    fn default() -> Self {
        Deck {
            zone: vec![],
            volume: 50,
            pads: vec![String::new(); PADS],
            colors: vec![NO_COLOR.to_string(); PADS],
            lights: vec![],
            sync: false,
            light_color: LIGHT_COLOR.to_string(),
            light_colors: vec![],
            light_brightness: 70,
            track_colors: BTreeMap::new(),
            light_effect: "fixed".to_string(),
            light_speed: "medium".to_string(),
            light_offset_ms: 0,
        }
    }
}

/// What the store keeps of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub decks: [Deck; 2],
    /// 0: deck A only, 100: deck B only.
    pub crossfader: i64,
    pub master: i64,
    pub fade_s: i64,
}

impl Default for Table {
    fn default() -> Self {
        Table { decks: [Deck::default(), Deck::default()], crossfader: 50, master: 100, fade_s: 8 }
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or_default().to_string()).collect()).unwrap_or_default()
}

fn padded(mut v: Vec<String>) -> Vec<String> {
    v.resize(PADS, String::new());
    v
}

impl Table {
    pub fn from_json(v: &Value) -> Table {
        let mut t = Table::default();
        for (i, d) in v["decks"].as_array().into_iter().flatten().take(2).enumerate() {
            let ids = |k: &str| d[k].as_array().map(|z| z.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
            t.decks[i] = Deck {
                zone: ids("zone"),
                volume: d["volume"].as_i64().unwrap_or(50).clamp(0, 100),
                pads: padded(strings(&d["pads"])),
                colors: padded(strings(&d["colors"])),
                lights: ids("lights"),
                sync: d["sync"].as_bool().unwrap_or(false),
                light_color: d["light_color"].as_str().filter(|c| hex_color(c) && !c.is_empty()).unwrap_or(LIGHT_COLOR).to_string(),
                light_colors: strings(&d["light_colors"]).into_iter().filter(|c| hex_color(c) && !c.is_empty()).take(MAX_COLORS).collect(),
                light_brightness: d["light_brightness"].as_i64().unwrap_or(70).clamp(1, 100),
                track_colors: d["track_colors"]
                    .as_object()
                    .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str().filter(|c| hex_color(c) && !c.is_empty())?.to_string()))).collect())
                    .unwrap_or_default(),
                light_effect: d["light_effect"].as_str().filter(|e| EFFECTS.contains(e)).unwrap_or("fixed").to_string(),
                light_speed: d["light_speed"].as_str().filter(|e| SPEEDS.contains(e)).unwrap_or("medium").to_string(),
                light_offset_ms: d["light_offset_ms"].as_i64().unwrap_or(0).clamp(-1000, 1000),
            };
        }
        t.crossfader = v["crossfader"].as_i64().unwrap_or(50).clamp(0, 100);
        t.master = v["master"].as_i64().unwrap_or(100).clamp(0, 100);
        t.fade_s = v["fade_s"].as_i64().unwrap_or(8).clamp(0, 30);
        t
    }

    pub fn to_json(&self) -> Value {
        let decks: Vec<Value> = self
            .decks
            .iter()
            .map(|d| {
                json!({"zone": d.zone, "volume": d.volume, "pads": d.pads, "colors": d.colors, "lights": d.lights, "sync": d.sync,
                    "light_color": d.light_color, "light_colors": d.light_colors, "light_brightness": d.light_brightness, "track_colors": d.track_colors,
                    "light_effect": d.light_effect, "light_speed": d.light_speed, "light_offset_ms": d.light_offset_ms})
            })
            .collect();
        json!({"decks": decks, "crossfader": self.crossfader, "master": self.master, "fade_s": self.fade_s})
    }

    /// The share of a deck (0: A, 1: B) at this position of the crossfader: full until the middle,
    /// then down to nothing at the other end.
    pub fn gain(deck: usize, crossfader: i64) -> f64 {
        let x = crossfader.clamp(0, 100) as f64;
        let toward = if deck == 0 { 100.0 - x } else { x };
        (toward / 50.0).min(1.0)
    }

    /// The volume of each speaker of the decks (its id, the deck), at this position of the
    /// crossfader.
    pub fn volumes(&self, crossfader: i64) -> Vec<(i64, usize, i64)> {
        let mut out = vec![];
        for (i, d) in self.decks.iter().enumerate() {
            let v = d.volume as f64 * Table::gain(i, crossfader) * self.master as f64 / 100.0;
            out.extend(d.zone.iter().map(|id| (*id, i, v.round() as i64)));
        }
        out
    }

    /// Puts a light on a deck, or takes it off: a light follows one deck at most.
    pub fn toggle_light(&mut self, deck: usize, light: i64) -> bool {
        if let Some(at) = self.decks[deck].lights.iter().position(|id| *id == light) {
            self.decks[deck].lights.remove(at);
            return false;
        }
        self.decks[1 - deck].lights.retain(|id| *id != light);
        self.decks[deck].lights.push(light);
        true
    }

    /// The colour a deck's lights take while this track plays.
    pub fn look(&self, deck: usize, title: Option<&str>) -> &str {
        let d = &self.decks[deck];
        title.and_then(|t| d.track_colors.get(t)).map(String::as_str).unwrap_or(&d.light_color)
    }

    /// Puts a speaker on a deck, or takes it off: a speaker plays on one deck at most, unless it
    /// plays several streams (`shared`), which then plays alone on the deck.
    pub fn toggle(&mut self, deck: usize, speaker: i64, shared: impl Fn(i64) -> bool) -> bool {
        if let Some(at) = self.decks[deck].zone.iter().position(|id| *id == speaker) {
            self.decks[deck].zone.remove(at);
            return false;
        }
        if shared(speaker) {
            self.decks[deck].zone = vec![speaker];
        } else {
            self.decks[1 - deck].zone.retain(|id| *id != speaker);
            self.decks[deck].zone.retain(|id| !shared(*id));
            self.decks[deck].zone.push(speaker);
        }
        true
    }
}

/// A speaker of the home, as Breezone gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Speaker {
    pub id: i64,
    pub name: String,
    pub available: bool,
    pub state: Map<String, Value>,
    /// How many streams it plays at once (1: one deck at most).
    pub streams: i64,
}

impl Speaker {
    /// A speaker (the lights the table may drive come in the same list).
    pub fn from_json(v: &Value) -> Option<Speaker> {
        if v["type"].as_str().is_some_and(|t| t != "speaker") {
            return None;
        }
        Some(Speaker {
            id: v["id"].as_i64()?,
            name: v["name"].as_str().unwrap_or_default().to_string(),
            available: v["available"].as_bool().unwrap_or(false),
            state: v["state"].as_object().cloned().unwrap_or_default(),
            streams: v["state"]["streams"].as_i64().unwrap_or(1).max(1),
        })
    }

    /// It plays both decks, each on its own stream.
    pub fn shared(&self) -> bool {
        self.streams > 1
    }

    /// The speaker as a deck hears it: the state of the deck's stream when it plays several.
    pub fn on(&self, deck: usize) -> Speaker {
        if !self.shared() {
            return self.clone();
        }
        let state = self.state.get("stream_states").and_then(|v| v.get(deck)).and_then(Value::as_object).cloned().unwrap_or_default();
        Speaker { state, ..self.clone() }
    }

    fn volume(&self) -> Option<i64> {
        self.state.get("volume").and_then(Value::as_i64)
    }

    /// Where its song is at `now_ms`, extrapolated at its speed: to the millisecond when it tells
    /// so (a browser), else from its position in seconds.
    pub fn position_at(&self, now_ms: i64) -> Option<i64> {
        let int = |k: &str| self.state.get(k).and_then(Value::as_i64);
        let rate = int("rate").unwrap_or(100);
        let playing = self.state.get("playing").and_then(Value::as_bool) == Some(true);
        match (int("track_position_ms"), int("track_position_at")) {
            (Some(p), Some(at)) => Some(p + if playing { (now_ms - at).max(0) * rate / 100 } else { 0 }),
            _ => int("track_position").map(|s| s * 1000),
        }
    }

    /// The names of the speakers it plays with now.
    fn group(&self) -> Vec<&str> {
        self.state.get("group").and_then(Value::as_str).map(|g| g.split(" + ").collect()).unwrap_or_default()
    }
}

/// A light of the home, as Breezone gives it: a lamp, or an entertainment area that streams.
#[derive(Debug, Clone, PartialEq)]
pub struct Light {
    pub id: i64,
    pub name: String,
    pub available: bool,
    /// An entertainment area (`light.show@1`): the names of its lamps.
    pub area: Option<Vec<String>>,
}

impl Light {
    pub fn from_json(v: &Value) -> Option<Light> {
        (v["type"].as_str() == Some("light")).then_some(())?;
        let area = v["traits"].as_array().is_some_and(|t| t.iter().any(|x| x == "light.show@1")).then(|| strings(&v["state"]["lights"]));
        Some(Light { id: v["id"].as_i64()?, name: v["name"].as_str().unwrap_or_default().to_string(), available: v["available"].as_bool().unwrap_or(false), area })
    }
}

/// What a deck last told its real-time areas: which, what (all but where the song is), and when
/// the song began, as told then (ms since 1970).
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    areas: Vec<i64>,
    what: Value,
    origin_ms: Option<i64>,
}

/// Where a song is: its position (ms) at a time (ms since 1970), told to the millisecond by the
/// speaker (a browser), or else by the second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub ms: i64,
    pub at_ms: i64,
    pub precise: bool,
}

impl Position {
    /// When the song began (at its speed).
    fn origin_ms(&self) -> i64 {
        self.at_ms - self.ms
    }
}

/// The song may be that far from where the areas think it is before they are told again (a seek,
/// the speaker's clock): told by the second, or to the millisecond (a speed other than 100 %).
const DRIFT_MS: i64 = 1500;
const PRECISE_DRIFT_MS: i64 = 60;

const DECKS: [&str; 2] = ["deck_a", "deck_b"];
const PADS_OF: [&str; 2] = ["pads_a", "pads_b"];

fn deck_of(reference: &str, among: [&str; 2]) -> Option<usize> {
    among.iter().position(|r| *r == reference)
}

/// The state of a deck: what its leader plays, its volume, its speakers, the speakers it may take.
pub fn deck_state(table: &Table, deck: usize, speakers: &[Speaker], lights: &[Light]) -> State {
    let d = &table.decks[deck];
    let zone: Vec<Speaker> = d.zone.iter().filter_map(|id| speakers.iter().find(|s| s.id == *id)).map(|s| s.on(deck)).collect();
    let leader = zone.first();
    let mut s = Map::new();
    let told = |k: &str| leader.and_then(|l| l.state.get(k)).filter(|v| !v.is_null()).cloned();
    s.insert("playing".into(), json!(told("playing").and_then(|v| v.as_bool()).unwrap_or(false)));
    s.insert("volume".into(), json!(d.volume));
    for k in ["title", "artist", "station", "source", "favorite", "track_position", "track_duration", "bass", "treble", "loudness", "queue", "queue_kinds", "track", "track_url"] {
        if let Some(v) = told(k) {
            s.insert(k.into(), v);
        }
    }
    // The favourites are the household's: those of any speaker when the deck has none (it plays in
    // a browser, or is not given any yet).
    let source = leader.or_else(|| speakers.iter().find(|x| x.available && x.state.get("favorites").is_some_and(|v| !v.is_null())));
    for k in ["favorites", "favorite_arts", "favorite_services"] {
        if let Some(v) = source.and_then(|l| l.state.get(k)).filter(|v| !v.is_null()) {
            s.insert(k.into(), v.clone());
        }
    }
    let names: Vec<&str> = zone.iter().map(|z| z.name.as_str()).collect();
    if !names.is_empty() {
        s.insert("zone".into(), json!(names.join(" + ")));
    }
    s.insert("zone_speakers".into(), json!(names));
    s.insert("speakers".into(), json!(speakers.iter().filter(|x| x.available).map(|x| x.name.as_str()).collect::<Vec<_>>()));
    let own: Vec<&str> = d.lights.iter().filter_map(|id| lights.iter().find(|l| l.id == *id)).map(|l| l.name.as_str()).collect();
    s.insert("deck_lights".into(), json!(own));
    s.insert("lights".into(), json!(lights.iter().filter(|l| l.available).map(|l| l.name.as_str()).collect::<Vec<_>>()));
    s.insert("sync".into(), json!(d.sync));
    s.insert("light_color".into(), json!(d.light_color));
    s.insert("light_colors".into(), json!(d.light_colors));
    s.insert("light_brightness".into(), json!(d.light_brightness));
    s.insert("light_effect".into(), json!(d.light_effect));
    s.insert("light_speed".into(), json!(d.light_speed));
    s.insert("light_offset".into(), json!(d.light_offset_ms));
    // The colour of each track of the queue ("": the deck's).
    if let Some(queue) = s.get("queue").and_then(Value::as_array) {
        let colors: Vec<&str> = queue.iter().map(|q| q.as_str().and_then(|t| d.track_colors.get(t)).map(String::as_str).unwrap_or("")).collect();
        s.insert("track_colors".into(), json!(colors));
    }
    s
}

/// The state of the pads of a deck: eight buttons, their names and colours.
pub fn pads_state(table: &Table, deck: usize) -> State {
    let d = &table.decks[deck];
    let mut s = Map::new();
    s.insert("buttons".into(), json!(PADS));
    s.insert("labels".into(), json!(d.pads));
    s.insert("colors".into(), json!(d.colors));
    s
}

/// A colour with its hue turned by `degrees` (saturation and lightness kept).
pub fn shift_hue(hex: &str, degrees: f64) -> String {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xffb46b);
    let (r, g, b) = (((v >> 16) & 255) as f64 / 255.0, ((v >> 8) & 255) as f64 / 255.0, (v & 255) as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return hex.to_lowercase();
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let h = (h + degrees).rem_euclid(360.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as i64 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", to(r), to(g), to(b))
}

/// How loud a song is around a second of it (the loudest tenth of that second), 0 to 1.
pub fn level_at(profile: &[u8], second: f64) -> Option<f64> {
    let at = (second.max(0.0) * 10.0) as usize;
    let window = profile.get(at..(at + 10).min(profile.len()))?;
    window.iter().max().map(|v| *v as f64 / 255.0)
}

fn hex_color(c: &str) -> bool {
    c.is_empty() || (c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()))
}

const PLAYER: &str = "media.player";

/// An action of a speaker for a deck: on the deck's stream when it plays several.
pub(crate) fn send(speaker: &Speaker, deck: usize, action: &str, params: Value) -> Result<()> {
    let mut params = params;
    if speaker.shared() {
        params["stream"] = json!(deck);
    }
    host::act(speaker.id, PLAYER, action, &params)
}

/// What a deck's lights were last set to: the lights, the colour of each, the brightness.
type Applied = (Vec<i64>, Vec<String>, i64);

pub struct Ambiance {
    /// Per deck, what its lights were last set to (set again only when it changes).
    applied: RefCell<[Option<Applied>; 2]>,
    /// Per deck, the position its leader last told and when (to know where the song is between two
    /// readings), and the profile of the song it plays.
    heard: RefCell<[Option<(i64, i64)>; 2]>,
    profiles: RefCell<HashMap<String, Vec<u8>>>,
    /// Per deck, what its real-time areas were last told.
    shown: RefCell<[Option<Shown>; 2]>,
}

impl Ambiance {
    fn table() -> Table {
        host::store_get("table").and_then(|b| breezone_module_sdk::serde_json::from_slice(&b).ok()).map(|v: Value| Table::from_json(&v)).unwrap_or_default()
    }

    pub(crate) fn save(t: &Table) {
        host::store_set("table", Some(t.to_json().to_string().as_bytes()));
    }

    fn speakers() -> Result<Vec<Speaker>> {
        Ok(host::devices()?.iter().filter_map(Speaker::from_json).collect())
    }

    /// The speakers and the lights of the home.
    fn home() -> Result<(Vec<Speaker>, Vec<Light>)> {
        let all = host::devices()?;
        Ok((all.iter().filter_map(Speaker::from_json).collect(), all.iter().filter_map(Light::from_json).collect()))
    }

    /// In sync, while the deck plays: what its lights should show now (the colour of the track
    /// playing, else the deck's, brought to life by its effect), and the fade to get there.
    fn wanted(&self, t: &Table, src: usize, deck: usize, leader: &Speaker, now: i64) -> (String, i64, i64) {
        let d = &t.decks[src];
        let title = leader.state.get("title").and_then(Value::as_str);
        let color = t.look(src, title).to_string();
        let full = d.light_brightness;
        let p = period(&d.light_speed);
        let step = now.div_euclid(p);
        let low = (full / 4).max(1);
        let breathe = (color.clone(), if step % 2 == 0 { full } else { low }, p * 1000);
        match d.light_effect.as_str() {
            "breathe" => breathe,
            "cycle" => {
                let sway = [0.0, 25.0, 0.0, -25.0][step.rem_euclid(4) as usize];
                (shift_hue(&color, sway), full, p * 1000)
            }
            "beat" => {
                let url = leader.state.get("track_url").and_then(Value::as_str);
                let position = leader.state.get("track_position").and_then(Value::as_i64);
                let (Some(url), Some(position)) = (url, position) else { return breathe };
                // Where the song is now: the position last told, and the time since.
                let second = self.song_second(deck, position, now) as f64;
                let mut profiles = self.profiles.borrow_mut();
                if !profiles.contains_key(url) {
                    let Some(p) = host::media_profile(url) else { return breathe };
                    // One song at a time per deck is enough.
                    if profiles.len() > 8 {
                        profiles.clear();
                    }
                    profiles.insert(url.to_string(), p);
                }
                match level_at(&profiles[url], second) {
                    // Never quite out: from a quarter of the brightness to all of it.
                    Some(level) => {
                        let b = (full as f64 * (0.25 + 0.75 * level)).round() as i64;
                        // Small changes are not worth a command.
                        (color, (b / 5 * 5).max(1), 800)
                    }
                    None => breathe,
                }
            }
            _ => (color, full, 1000),
        }
    }

    /// Sets a deck's lights to what they should show, when that changed since they were last set;
    /// its real-time areas are told what to stream.
    fn apply_lights(&self, t: &Table, deck: usize, speakers: &[Speaker], lights: &[Light]) {
        let own = &t.decks[deck];
        // What they show: this deck, or the other when it has no lights of its own and is heard more.
        let src = Ambiance::shown_deck(t, deck, speakers);
        let d = &t.decks[src];
        let leader = d.zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id)).map(|s| s.on(src));
        let leader = leader.as_ref();
        let playing = leader.and_then(|l| l.state.get("playing")?.as_bool()) == Some(true);
        // The sound of a TV or of a line-in going through the speakers is no music of the deck.
        let music = leader.and_then(|l| l.state.get("source")?.as_str()).is_none_or(|s| !matches!(s, "tv" | "line_in"));
        let playing = playing && music;
        let mine: Vec<&Light> = own.lights.iter().filter_map(|id| lights.iter().find(|l| l.id == *id && l.available)).collect();
        let areas: Vec<i64> = if own.sync && playing { mine.iter().filter(|l| l.area.is_some()).map(|l| l.id).collect() } else { vec![] };
        let (Some(leader), true, true) = (leader, own.sync, playing) else {
            self.applied.borrow_mut()[deck] = None;
            self.heard.borrow_mut()[deck] = None;
            self.show_areas(deck, &[], Value::Null, None);
            return;
        };
        let now = host::now();
        // The lamps of an area the deck streams to take no other command.
        let streamed: Vec<&str> = mine.iter().filter_map(|l| l.area.as_ref()).flatten().map(String::as_str).collect();
        let ids: Vec<i64> = mine.iter().filter(|l| l.area.is_none() && !streamed.contains(&l.name.as_str())).map(|l| l.id).collect();
        if !areas.is_empty() {
            let title = leader.state.get("title").and_then(Value::as_str);
            let url = leader.state.get("track_url").and_then(Value::as_str);
            let int = |k: &str| leader.state.get(k).and_then(Value::as_i64);
            let position = match (int("track_position_ms"), int("track_position_at")) {
                (Some(ms), Some(at_ms)) => Some(Position { ms, at_ms, precise: true }),
                _ => int("track_position").map(|p| Position { ms: self.song_second(deck, p, now) * 1000 + 500, at_ms: now * 1000, precise: false }),
            };
            let mut what = json!({"color": t.look(src, title), "brightness": d.light_brightness, "effect": d.light_effect, "speed": d.light_speed, "url": url, "offset_ms": own.light_offset_ms});
            if !d.light_colors.is_empty() {
                what["colors"] = json!(d.light_colors);
            }
            self.show_areas(deck, &areas, what, position.filter(|_| url.is_some()));
        } else {
            self.show_areas(deck, &[], Value::Null, None);
        }
        let (color, brightness, fade) = self.wanted(t, src, deck, leader, now);
        // Several colours: each lamp takes one, and but fixed, they move on at the pace of the effect.
        let palette: Vec<&str> = std::iter::once(color.as_str()).chain(d.light_colors.iter().map(String::as_str)).collect();
        let turn = if d.light_effect == "fixed" { 0 } else { now.div_euclid(period(&d.light_speed)) as usize };
        let colors: Vec<String> = (0..ids.len()).map(|k| palette[(k + turn) % palette.len()].to_string()).collect();
        let want: Applied = (ids, colors, brightness);
        if self.applied.borrow()[deck].as_ref() == Some(&want) {
            return;
        }
        for (id, color) in want.0.iter().zip(&want.1) {
            // A light that refuses is not worth stopping the others.
            let _ = host::act(*id, "light", "set", &json!({"on": true, "color": color, "brightness": want.2, "transition_ms": fade}));
        }
        self.applied.borrow_mut()[deck] = Some(want);
    }

    /// Where the song a deck plays is now, in seconds: the position its leader last told, and the
    /// time since it told it.
    fn song_second(&self, deck: usize, position: i64, now: i64) -> i64 {
        let mut heard = self.heard.borrow_mut();
        let at = match heard[deck] {
            Some((p0, t0)) if p0 == position => t0,
            _ => {
                heard[deck] = Some((position, now));
                now
            }
        };
        position + now - at
    }

    /// Tells a deck's real-time areas what to stream (`what`, and where the song is), when that
    /// changed or the song is no longer where they think; the areas it no longer streams to stop.
    fn show_areas(&self, deck: usize, areas: &[i64], what: Value, position: Option<Position>) {
        let mut shown = self.shown.borrow_mut();
        let before = shown[deck].take();
        if let Some(b) = &before {
            for id in b.areas.iter().filter(|id| !areas.contains(id)) {
                let _ = host::act(*id, "light.show", "stop", &json!({}));
            }
        }
        if areas.is_empty() {
            return;
        }
        let drift = if position.is_some_and(|p| p.precise) { PRECISE_DRIFT_MS } else { DRIFT_MS };
        let drifted = |b: &Shown| match (b.origin_ms, position) {
            (Some(o), Some(p)) => (p.origin_ms() - o).abs() > drift,
            (None, None) => false,
            _ => true,
        };
        let same = before.as_ref().is_some_and(|b| b.areas == areas && b.what == what && !drifted(b));
        if same {
            shown[deck] = before;
            return;
        }
        let mut params = what.clone();
        if let Some(p) = position {
            params["position_ms"] = json!(p.ms);
            // Told to the millisecond: when, on the server's clock; else, the time it is asked.
            if p.precise {
                params["at_ms"] = json!(p.at_ms);
            }
        }
        if params["url"].is_null() {
            params.as_object_mut().map(|o| o.remove("url"));
        }
        if params["colors"].as_array().is_none_or(Vec::is_empty) {
            params.as_object_mut().map(|o| o.remove("colors"));
        }
        for id in areas {
            // A server before 0.16.0-beta.9 refuses any list: the lamps then take the colour alone.
            let told = host::act(*id, "light.show", "show", &params).or_else(|e| match params.as_object() {
                Some(o) if o.contains_key("colors") && e.to_string().contains("colors") => {
                    let mut alone = o.clone();
                    alone.remove("colors");
                    host::act(*id, "light.show", "show", &Value::Object(alone))
                }
                _ => Err(e),
            });
            // An area that refuses (its bridge not linked) is not worth stopping the others.
            if let Err(e) = told {
                host::log("warn", &format!("real-time area {id}: {e}"));
            }
        }
        shown[deck] = Some(Shown { areas: areas.to_vec(), what, origin_ms: position.map(|p| p.origin_ms()) });
    }

    /// The deck heard: the one playing, or of the two, the one the crossfader favours (A in the
    /// middle). None when neither plays.
    pub(crate) fn heard_deck(t: &Table, speakers: &[Speaker]) -> Option<usize> {
        let playing =
            |deck: usize| t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id)).and_then(|s| s.on(deck).state.get("playing")?.as_bool()) == Some(true);
        match (playing(0), playing(1)) {
            (true, true) => Some(if t.crossfader > 50 { 1 } else { 0 }),
            (true, false) => Some(0),
            (false, true) => Some(1),
            _ => None,
        }
    }

    /// The deck a deck's lights show: its own, or the other when that one has no lights and is
    /// the one heard (the lights follow the mix).
    fn shown_deck(t: &Table, deck: usize, speakers: &[Speaker]) -> usize {
        let other = 1 - deck;
        if t.decks[other].lights.is_empty() && Ambiance::heard_deck(t, speakers) == Some(other) {
            other
        } else {
            deck
        }
    }

    /// Sets the volume of each speaker of the decks, those that differ only.
    pub(crate) fn apply_volumes(t: &Table, crossfader: i64, speakers: &[Speaker], last: &mut HashMap<(i64, usize), i64>) -> Result<()> {
        for (id, deck, v) in t.volumes(crossfader) {
            let Some(s) = speakers.iter().find(|s| s.id == id && s.available).map(|s| s.on(deck)) else { continue };
            let now = last.get(&(id, deck)).copied().or_else(|| s.volume());
            if now == Some(v) {
                continue;
            }
            send(&s, deck, "set", json!({"volume": v}))?;
            last.insert((id, deck), v);
        }
        Ok(())
    }

    /// Groups the speakers of a deck behind its leader; gives the leader, as the deck hears it.
    pub(crate) fn group(t: &Table, deck: usize, speakers: &[Speaker]) -> Result<Speaker> {
        let zone: Vec<&Speaker> = t.decks[deck].zone.iter().filter_map(|id| speakers.iter().find(|s| s.id == *id && s.available)).collect();
        let leader = zone.first().map(|s| s.on(deck)).ok_or_else(|| Error::Invalid("this deck has no speaker: add one first".into()))?;
        // A speaker of several streams plays alone.
        if leader.shared() {
            return Ok(leader);
        }
        for s in zone.iter().skip(1).filter(|s| !s.shared()) {
            if !s.group().contains(&leader.name.as_str()) {
                host::act(s.id, PLAYER, "join", &json!({"speaker": leader.name}))?;
            }
        }
        Ok(leader)
    }

    fn act_deck(deck: usize, action: &str, params: &State) -> Result<()> {
        let mut t = Ambiance::table();
        let speakers = Ambiance::speakers()?;
        match action {
            "set" => {
                if let Some(v) = params.get("volume").and_then(Value::as_i64) {
                    t.decks[deck].volume = v.clamp(0, 100);
                    Ambiance::save(&t);
                    Ambiance::apply_volumes(&t, t.crossfader, &speakers, &mut HashMap::new())?;
                }
                if let Some(on) = params.get("playing").and_then(Value::as_bool) {
                    // During a scenario, a deck paused pauses it all, and played, plays it on.
                    match scenario::running().map(|r| r.paused.is_some()) {
                        Some(false) if !on => return scenario::pause(&mut t, &speakers, None),
                        Some(true) if on => return scenario::resume(&t, &speakers),
                        _ => {}
                    }
                    let leader = Ambiance::group(&t, deck, &speakers)?;
                    send(&leader, deck, "set", json!({"playing": on}))?;
                }
                Ok(())
            }
            "previous" | "next" => {
                let leader = Ambiance::group(&t, deck, &speakers)?;
                send(&leader, deck, action, json!({}))
            }
            "play_favorite" => {
                let favorite = params.get("favorite").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`favorite` is required".into()))?;
                let leader = Ambiance::group(&t, deck, &speakers)?;
                Ambiance::apply_volumes(&t, t.crossfader, &speakers, &mut HashMap::new())?;
                send(&leader, deck, "play_favorite", json!({"favorite": favorite}))
            }
            "toggle_speaker" => {
                let name = params.get("speaker").and_then(Value::as_str).unwrap_or_default();
                let s = speakers.iter().find(|s| s.name == name).ok_or_else(|| Error::Invalid(format!("no speaker « {name} »")))?;
                let added = t.toggle(deck, s.id, |id| speakers.iter().any(|x| x.id == id && x.shared()));
                Ambiance::save(&t);
                if added {
                    // A deck that plays takes it in its group at once.
                    let playing =
                        t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|x| x.id == *id)).and_then(|l| l.on(deck).state.get("playing")?.as_bool()) == Some(true);
                    if playing && t.decks[deck].zone.len() > 1 {
                        Ambiance::group(&t, deck, &speakers)?;
                    }
                    Ambiance::apply_volumes(&t, t.crossfader, &speakers, &mut HashMap::new())?;
                } else if !s.shared() && !s.group().is_empty() {
                    host::act(s.id, PLAYER, "leave", &json!({}))?;
                }
                Ok(())
            }
            // Within the track its leader plays (music only: a radio has no position).
            "seek" => {
                let at = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("`position` is required".into()))?;
                let leader = Ambiance::group(&t, deck, &speakers)?;
                send(&leader, deck, "seek", json!({"position": at.max(0)}))
            }
            // A file Breezone serves (dropped on the deck), and the queue of its leader, edited title
            // by title.
            "play_url" | "queue_url" | "play_track" | "insert_url" | "remove_track" | "move_track" | "clear_queue" => {
                let leader = Ambiance::group(&t, deck, &speakers)?;
                if action == "play_url" {
                    Ambiance::apply_volumes(&t, t.crossfader, &speakers, &mut HashMap::new())?;
                }
                send(&leader, deck, action, Value::Object(params.clone()))
            }
            // The sound of every speaker of the deck.
            "tone" => {
                let mut sound = Map::new();
                for k in ["bass", "treble", "loudness"] {
                    if let Some(v) = params.get(k) {
                        sound.insert(k.into(), v.clone());
                    }
                }
                if sound.is_empty() {
                    return Err(Error::Invalid("nothing to set".into()));
                }
                let zone: Vec<&Speaker> = t.decks[deck].zone.iter().filter_map(|id| speakers.iter().find(|s| s.id == *id && s.available)).collect();
                if zone.is_empty() {
                    return Err(Error::Invalid("this deck has no speaker: add one first".into()));
                }
                for s in zone {
                    send(s, deck, "tone", Value::Object(sound.clone()))?;
                }
                Ok(())
            }
            "set_pad" => {
                let pad = params.get("pad").and_then(Value::as_i64).filter(|p| (1..=PADS as i64).contains(p)).ok_or_else(|| Error::Invalid("`pad`: 1 to 8".into()))? as usize - 1;
                if let Some(name) = params.get("name").and_then(Value::as_str) {
                    t.decks[deck].pads[pad] = name.trim().chars().take(40).collect();
                }
                // An empty colour gives the pad back the colour of its deck.
                if let Some(color) = params.get("color").and_then(Value::as_str).filter(|c| !c.is_empty()) {
                    if !hex_color(color) {
                        return Err(Error::Invalid("`color`: #rrggbb".into()));
                    }
                    t.decks[deck].colors[pad] = color.to_lowercase();
                } else if params.get("color").and_then(Value::as_str) == Some("") {
                    t.decks[deck].colors[pad] = String::new();
                }
                Ambiance::save(&t);
                Ok(())
            }
            "toggle_light" => {
                let name = params.get("light").and_then(Value::as_str).unwrap_or_default();
                let lights: Vec<Light> = host::devices()?.iter().filter_map(Light::from_json).collect();
                let l = lights.iter().find(|l| l.name == name).ok_or_else(|| Error::Invalid(format!("no light « {name} »")))?;
                t.toggle_light(deck, l.id);
                Ambiance::save(&t);
                Ok(())
            }
            "set_lights" => {
                if let Some(on) = params.get("sync").and_then(Value::as_bool) {
                    t.decks[deck].sync = on;
                }
                if let Some(color) = params.get("color").and_then(Value::as_str) {
                    if color.is_empty() || !hex_color(color) {
                        return Err(Error::Invalid("`color`: #rrggbb".into()));
                    }
                    t.decks[deck].light_color = color.to_lowercase();
                    t.decks[deck].light_colors.clear();
                }
                if let Some(b) = params.get("brightness").and_then(Value::as_i64) {
                    t.decks[deck].light_brightness = b.clamp(1, 100);
                }
                if let Some(e) = params.get("effect").and_then(Value::as_str) {
                    if !EFFECTS.contains(&e) {
                        return Err(Error::Invalid("`effect`: fixed, breathe, cycle or beat".into()));
                    }
                    t.decks[deck].light_effect = e.to_string();
                }
                if let Some(v) = params.get("speed").and_then(Value::as_str) {
                    if !SPEEDS.contains(&v) {
                        return Err(Error::Invalid("`speed`: slow, medium or fast".into()));
                    }
                    t.decks[deck].light_speed = v.to_string();
                }
                if let Some(ms) = params.get("offset_ms").and_then(Value::as_i64) {
                    t.decks[deck].light_offset_ms = ms.clamp(-1000, 1000);
                }
                Ambiance::save(&t);
                Ok(())
            }
            // An empty colour gives the track back the deck's.
            "set_track_color" => {
                let title = params.get("title").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| Error::Invalid("`title` is required".into()))?;
                let color = params.get("color").and_then(Value::as_str).unwrap_or_default();
                if !hex_color(color) {
                    return Err(Error::Invalid("`color`: #rrggbb".into()));
                }
                if color.is_empty() {
                    t.decks[deck].track_colors.remove(title);
                } else {
                    t.decks[deck].track_colors.insert(title.to_string(), color.to_lowercase());
                }
                Ambiance::save(&t);
                Ok(())
            }
            other => Err(Error::Unsupported(format!("audio.deck.{other}"))),
        }
    }

    fn act_table(action: &str, params: &State) -> Result<()> {
        let mut t = Ambiance::table();
        let speakers = Ambiance::speakers()?;
        let int = |k: &str| params.get(k).and_then(Value::as_i64);
        match action {
            "set" => {
                if let Some(v) = int("crossfader") {
                    t.crossfader = v.clamp(0, 100);
                }
                if let Some(v) = int("master") {
                    t.master = v.clamp(0, 100);
                }
                if let Some(v) = int("fade_s") {
                    t.fade_s = v.clamp(0, 30);
                }
                Ambiance::save(&t);
                Ambiance::apply_volumes(&t, t.crossfader, &speakers, &mut HashMap::new())
            }
            // The crossfader moved step by step, every quarter of a second, during the fade.
            "fade" => {
                let to = int("crossfader").ok_or_else(|| Error::Invalid("`crossfader` is required".into()))?.clamp(0, 100);
                let from = t.crossfader;
                let steps = (t.fade_s * 4).max(1);
                let mut last = HashMap::new();
                for k in 1..=steps {
                    let at = from + (to - from) * k / steps;
                    Ambiance::apply_volumes(&t, at, &speakers, &mut last)?;
                    if k < steps {
                        host::wait(250);
                    }
                }
                t.crossfader = to;
                Ambiance::save(&t);
                Ok(())
            }
            "save_scenario" => {
                let definition = params.get("definition").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`definition` is required".into()))?;
                scenario::save(definition, params.get("previous").and_then(Value::as_str))
            }
            "delete_scenario" => scenario::delete(params.get("scenario").and_then(Value::as_str).unwrap_or_default()),
            "run_scenario" => {
                let name = params.get("scenario").and_then(Value::as_str).unwrap_or_default();
                let step = params.get("step").and_then(Value::as_i64).unwrap_or(1).max(1) as usize - 1;
                scenario::run(&mut t, name, step, &speakers)
            }
            "scenario_next" => scenario::go(&mut t, 1, &speakers),
            "scenario_previous" => scenario::go(&mut t, -1, &speakers),
            // The steps stop, and the decks with them.
            "stop_scenario" => {
                scenario::set_running(None);
                scenario::stop_decks(&t, &speakers);
                Ok(())
            }
            "pause_scenario" => scenario::pause(&mut t, &speakers, None),
            "resume_scenario" => scenario::resume(&t, &speakers),
            other => Err(Error::Unsupported(format!("audio.mixer.{other}"))),
        }
    }
}

impl Driver for Ambiance {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Ambiance { applied: RefCell::new([None, None]), heard: RefCell::new([None, None]), profiles: RefCell::new(HashMap::new()), shown: RefCell::new([None, None]) })
    }

    fn describe(&self) -> Result<Described> {
        Ok(Described {
            model: "Table d'ambiance".into(),
            firmware: None,
            identity: None,
            devices: vec![
                device("deck_a", "audio.deck", &["audio.deck@1"], "Platine A"),
                device("deck_b", "audio.deck", &["audio.deck@1"], "Platine B"),
                device("table", "audio.mixer", &["audio.mixer@1"], "Table"),
                device("pads_a", "button", &["button@1"], "Pads A"),
                device("pads_b", "button", &["button@1"], "Pads B"),
            ],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut t = Ambiance::table();
        let (speakers, lights) = Ambiance::home()?;
        let now = host::now();
        scenario::tick(&mut t, &speakers, now);
        let mut out = vec![];
        for (i, r) in DECKS.iter().enumerate() {
            self.apply_lights(&t, i, &speakers, &lights);
            out.push((r.to_string(), deck_state(&t, i, &speakers, &lights)));
            out.push((PADS_OF[i].to_string(), pads_state(&t, i)));
        }
        let mut table = Map::new();
        table.insert("crossfader".into(), json!(t.crossfader));
        table.insert("master".into(), json!(t.master));
        table.insert("fade_s".into(), json!(t.fade_s));
        scenario::state(&mut table, now, scenario::position(&t, &speakers, now));
        out.push(("table".into(), table));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (trait_name, deck_of(reference, DECKS)) {
            ("audio.deck", Some(deck)) => {
                Ambiance::act_deck(deck, action, params)?;
                // A change of the lights shows at once, not at the next reading.
                if matches!(action, "toggle_light" | "set_lights" | "set_track_color" | "play_url" | "play_track" | "next" | "previous") {
                    let (speakers, lights) = Ambiance::home()?;
                    self.apply_lights(&Ambiance::table(), deck, &speakers, &lights);
                }
                Ok(())
            }
            ("audio.mixer", _) if reference == "table" => Ambiance::act_table(action, params),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        Ok(Ambiance::table().to_json())
    }
}

module!(Ambiance);

#[cfg(test)]
mod tests;
