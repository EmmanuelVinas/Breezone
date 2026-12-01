//! A table of ambience: two decks (`audio.deck@1`) each playing on its own speakers, a table
//! (`audio.mixer@1`) whose crossfader lowers one deck's speakers while it raises the other's, and
//! eight pads per deck (`button@1`) the automations listen to.
//!
//! The speakers belong to other modules (Sonos…): the table reads and drives them through Breezone
//! (`host::devices`, `host::act`, `permissions.devices: ["speaker"]`). A speaker plays one stream,
//! so a deck plays on its speakers only, grouped behind the first of them (its leader); the volume
//! of each is the deck's volume, times the crossfader's share of that deck, times the main volume.
//! What the table keeps (the speakers of each deck, the volumes, the names of the pads) is in its
//! store.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Map, Result, State, Value};
use std::collections::HashMap;

/// The pads of a deck.
pub const PADS: usize = 8;
/// The colour of a pad nobody named.
const NO_COLOR: &str = "";

/// What the store keeps of a deck.
#[derive(Debug, Clone, PartialEq)]
pub struct Deck {
    /// The ids of its speakers (Breezone's), the leader first.
    pub zone: Vec<i64>,
    pub volume: i64,
    pub pads: Vec<String>,
    pub colors: Vec<String>,
}

impl Default for Deck {
    fn default() -> Self {
        Deck { zone: vec![], volume: 50, pads: vec![String::new(); PADS], colors: vec![NO_COLOR.to_string(); PADS] }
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
            t.decks[i] = Deck {
                zone: d["zone"].as_array().map(|z| z.iter().filter_map(Value::as_i64).collect()).unwrap_or_default(),
                volume: d["volume"].as_i64().unwrap_or(50).clamp(0, 100),
                pads: padded(strings(&d["pads"])),
                colors: padded(strings(&d["colors"])),
            };
        }
        t.crossfader = v["crossfader"].as_i64().unwrap_or(50).clamp(0, 100);
        t.master = v["master"].as_i64().unwrap_or(100).clamp(0, 100);
        t.fade_s = v["fade_s"].as_i64().unwrap_or(8).clamp(0, 30);
        t
    }

    pub fn to_json(&self) -> Value {
        let decks: Vec<Value> = self.decks.iter().map(|d| json!({"zone": d.zone, "volume": d.volume, "pads": d.pads, "colors": d.colors})).collect();
        json!({"decks": decks, "crossfader": self.crossfader, "master": self.master, "fade_s": self.fade_s})
    }

    /// The share of a deck (0: A, 1: B) at this position of the crossfader: full until the middle,
    /// then down to nothing at the other end.
    pub fn gain(deck: usize, crossfader: i64) -> f64 {
        let x = crossfader.clamp(0, 100) as f64;
        let toward = if deck == 0 { 100.0 - x } else { x };
        (toward / 50.0).min(1.0)
    }

    /// The volume of each speaker of the decks, at this position of the crossfader.
    pub fn volumes(&self, crossfader: i64) -> Vec<(i64, i64)> {
        let mut out = vec![];
        for (i, d) in self.decks.iter().enumerate() {
            let v = d.volume as f64 * Table::gain(i, crossfader) * self.master as f64 / 100.0;
            out.extend(d.zone.iter().map(|id| (*id, v.round() as i64)));
        }
        out
    }

    /// Puts a speaker on a deck, or takes it off: a speaker plays on one deck at most.
    pub fn toggle(&mut self, deck: usize, speaker: i64) -> bool {
        if let Some(at) = self.decks[deck].zone.iter().position(|id| *id == speaker) {
            self.decks[deck].zone.remove(at);
            return false;
        }
        self.decks[1 - deck].zone.retain(|id| *id != speaker);
        self.decks[deck].zone.push(speaker);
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
}

impl Speaker {
    pub fn from_json(v: &Value) -> Option<Speaker> {
        Some(Speaker {
            id: v["id"].as_i64()?,
            name: v["name"].as_str().unwrap_or_default().to_string(),
            available: v["available"].as_bool().unwrap_or(false),
            state: v["state"].as_object().cloned().unwrap_or_default(),
        })
    }

    fn volume(&self) -> Option<i64> {
        self.state.get("volume").and_then(Value::as_i64)
    }

    /// The names of the speakers it plays with now.
    fn group(&self) -> Vec<&str> {
        self.state.get("group").and_then(Value::as_str).map(|g| g.split(" + ").collect()).unwrap_or_default()
    }
}

const DECKS: [&str; 2] = ["deck_a", "deck_b"];
const PADS_OF: [&str; 2] = ["pads_a", "pads_b"];

fn deck_of(reference: &str, among: [&str; 2]) -> Option<usize> {
    among.iter().position(|r| *r == reference)
}

/// The state of a deck: what its leader plays, its volume, its speakers, the speakers it may take.
pub fn deck_state(table: &Table, deck: usize, speakers: &[Speaker]) -> State {
    let d = &table.decks[deck];
    let zone: Vec<&Speaker> = d.zone.iter().filter_map(|id| speakers.iter().find(|s| s.id == *id)).collect();
    let leader = zone.first();
    let mut s = Map::new();
    let told = |k: &str| leader.and_then(|l| l.state.get(k)).filter(|v| !v.is_null()).cloned();
    s.insert("playing".into(), json!(told("playing").and_then(|v| v.as_bool()).unwrap_or(false)));
    s.insert("volume".into(), json!(d.volume));
    for k in ["title", "artist", "station", "source", "favorite", "favorites", "track_position", "track_duration", "bass", "treble", "loudness", "queue", "track"] {
        if let Some(v) = told(k) {
            s.insert(k.into(), v);
        }
    }
    let names: Vec<&str> = zone.iter().map(|z| z.name.as_str()).collect();
    if !names.is_empty() {
        s.insert("zone".into(), json!(names.join(" + ")));
    }
    s.insert("zone_speakers".into(), json!(names));
    s.insert("speakers".into(), json!(speakers.iter().filter(|x| x.available).map(|x| x.name.as_str()).collect::<Vec<_>>()));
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

fn hex_color(c: &str) -> bool {
    c.is_empty() || (c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()))
}

const PLAYER: &str = "media.player";

pub struct Ambiance;

impl Ambiance {
    fn table() -> Table {
        host::store_get("table").and_then(|b| breezone_module_sdk::serde_json::from_slice(&b).ok()).map(|v: Value| Table::from_json(&v)).unwrap_or_default()
    }

    fn save(t: &Table) {
        host::store_set("table", Some(t.to_json().to_string().as_bytes()));
    }

    fn speakers() -> Result<Vec<Speaker>> {
        Ok(host::devices()?.iter().filter_map(Speaker::from_json).collect())
    }

    /// Sets the volume of each speaker of the decks, those that differ only.
    fn apply_volumes(t: &Table, crossfader: i64, speakers: &[Speaker], last: &mut HashMap<i64, i64>) -> Result<()> {
        for (id, v) in t.volumes(crossfader) {
            let now = last.get(&id).copied().or_else(|| speakers.iter().find(|s| s.id == id).and_then(Speaker::volume));
            if now == Some(v) || !speakers.iter().any(|s| s.id == id && s.available) {
                continue;
            }
            host::act(id, PLAYER, "set", &json!({"volume": v}))?;
            last.insert(id, v);
        }
        Ok(())
    }

    /// Groups the speakers of a deck behind its leader; gives the leader.
    fn group(t: &Table, deck: usize, speakers: &[Speaker]) -> Result<Speaker> {
        let zone: Vec<&Speaker> = t.decks[deck].zone.iter().filter_map(|id| speakers.iter().find(|s| s.id == *id && s.available)).collect();
        let leader = zone.first().copied().cloned().ok_or_else(|| Error::Invalid("this deck has no speaker: add one first".into()))?;
        for s in zone.iter().skip(1) {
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
                    let leader = Ambiance::group(&t, deck, &speakers)?;
                    host::act(leader.id, PLAYER, "set", &json!({"playing": on}))?;
                }
                Ok(())
            }
            "previous" | "next" => {
                let leader = Ambiance::group(&t, deck, &speakers)?;
                host::act(leader.id, PLAYER, action, &json!({}))
            }
            "play_favorite" => {
                let favorite = params.get("favorite").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`favorite` is required".into()))?;
                let leader = Ambiance::group(&t, deck, &speakers)?;
                Ambiance::apply_volumes(&t, t.crossfader, &speakers, &mut HashMap::new())?;
                host::act(leader.id, PLAYER, "play_favorite", &json!({"favorite": favorite}))
            }
            "toggle_speaker" => {
                let name = params.get("speaker").and_then(Value::as_str).unwrap_or_default();
                let s = speakers.iter().find(|s| s.name == name).ok_or_else(|| Error::Invalid(format!("no speaker « {name} »")))?;
                let added = t.toggle(deck, s.id);
                Ambiance::save(&t);
                if added {
                    // A deck that plays takes it in its group at once.
                    let playing = t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|x| x.id == *id)).and_then(|l| l.state.get("playing")?.as_bool()) == Some(true);
                    if playing && t.decks[deck].zone.len() > 1 {
                        Ambiance::group(&t, deck, &speakers)?;
                    }
                    Ambiance::apply_volumes(&t, t.crossfader, &speakers, &mut HashMap::new())?;
                } else if !s.group().is_empty() {
                    host::act(s.id, PLAYER, "leave", &json!({}))?;
                }
                Ok(())
            }
            // Within the track its leader plays (music only: a radio has no position).
            "seek" => {
                let at = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("`position` is required".into()))?;
                let leader = Ambiance::group(&t, deck, &speakers)?;
                host::act(leader.id, PLAYER, "seek", &json!({"position": at.max(0)}))
            }
            // A file Breezone serves (dropped on the deck), and the queue of its leader, edited title
            // by title.
            "play_url" | "queue_url" | "play_track" | "insert_url" | "remove_track" | "move_track" | "clear_queue" => {
                let leader = Ambiance::group(&t, deck, &speakers)?;
                if action == "play_url" {
                    Ambiance::apply_volumes(&t, t.crossfader, &speakers, &mut HashMap::new())?;
                }
                host::act(leader.id, PLAYER, action, &Value::Object(params.clone()))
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
                let zone: Vec<i64> = t.decks[deck].zone.iter().copied().filter(|id| speakers.iter().any(|s| s.id == *id && s.available)).collect();
                if zone.is_empty() {
                    return Err(Error::Invalid("this deck has no speaker: add one first".into()));
                }
                for id in zone {
                    host::act(id, PLAYER, "tone", &Value::Object(sound.clone()))?;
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
            other => Err(Error::Unsupported(format!("audio.mixer.{other}"))),
        }
    }
}

impl Driver for Ambiance {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Ambiance)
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
        let t = Ambiance::table();
        let speakers = Ambiance::speakers()?;
        let mut out = vec![];
        for (i, r) in DECKS.iter().enumerate() {
            out.push((r.to_string(), deck_state(&t, i, &speakers)));
            out.push((PADS_OF[i].to_string(), pads_state(&t, i)));
        }
        let mut table = Map::new();
        table.insert("crossfader".into(), json!(t.crossfader));
        table.insert("master".into(), json!(t.master));
        table.insert("fade_s".into(), json!(t.fade_s));
        out.push(("table".into(), table));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (trait_name, deck_of(reference, DECKS)) {
            ("audio.deck", Some(deck)) => Ambiance::act_deck(deck, action, params),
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
