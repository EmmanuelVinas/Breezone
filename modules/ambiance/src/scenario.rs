//! Scenarios: steps played one after the other on the decks. Each step says where (deck A, B, or
//! both with the same music), what (a Sonos favourite, or songs Breezone serves), the colour and the
//! effect of the lights, the crossfade to it, where the crossfader stops (all to its deck by default,
//! the middle to keep the other deck heard), and when the next step comes (by hand, after a time, at
//! the end of the track). The table plays them itself, page closed: its reading, every second,
//! moves the crossfader and moves on.

use super::*;

/// The most scenarios kept, and steps in one.
pub const MAX_SCENARIOS: usize = 50;
pub const MAX_STEPS: usize = 20;
/// A step that ends with its track waits this long before listening for the end: the speaker may
/// still tell the track before.
const SETTLE_S: i64 = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// "a" | "b" | "both"
    pub deck: String,
    pub favorite: Option<String>,
    pub songs: Vec<Song>,
    pub color: String,
    pub effect: String,
    pub speed: String,
    /// The crossfade to this step, in seconds.
    pub fade_s: i64,
    /// Where the crossfader stops, 0 (A) … 100 (B); none: all to the step's deck.
    pub crossfader: Option<i64>,
    /// "manual" | "after" | "end"
    pub next: String,
    pub after_s: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    pub name: String,
    pub steps: Vec<Step>,
}

fn invalid(m: impl Into<String>) -> Error {
    Error::Invalid(m.into())
}

impl Step {
    pub fn from_json(v: &Value) -> Result<Step> {
        let text = |k: &str| v[k].as_str().map(str::trim).unwrap_or_default().to_string();
        let deck = text("deck");
        if !["a", "b", "both"].contains(&deck.as_str()) {
            return Err(invalid("`deck`: a, b or both"));
        }
        let favorite = Some(text("favorite")).filter(|f| !f.is_empty());
        let songs: Vec<Song> = v["songs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| {
                let url = s["url"].as_str()?.trim();
                // A song Breezone serves comes as its path on the server; saved earlier, as an address.
                (url.starts_with("/media/") || url.starts_with("http")).then(|| Song { url: url.to_string(), title: s["title"].as_str().unwrap_or_default().trim().to_string() })
            })
            .take(200)
            .collect();
        if favorite.is_none() && songs.is_empty() {
            return Err(invalid("a step plays a favourite or songs"));
        }
        let color = text("color").to_lowercase();
        if color.is_empty() || !hex_color(&color) {
            return Err(invalid("`color`: #rrggbb"));
        }
        let effect = Some(text("effect")).filter(|e| !e.is_empty()).unwrap_or_else(|| "fixed".into());
        let speed = Some(text("speed")).filter(|e| !e.is_empty()).unwrap_or_else(|| "medium".into());
        if !EFFECTS.contains(&effect.as_str()) || !SPEEDS.contains(&speed.as_str()) {
            return Err(invalid("`effect` or `speed`: unknown"));
        }
        let next = Some(text("next")).filter(|e| !e.is_empty()).unwrap_or_else(|| "manual".into());
        if !["manual", "after", "end"].contains(&next.as_str()) {
            return Err(invalid("`next`: manual, after or end"));
        }
        let after_s = v["after_s"].as_i64().unwrap_or(180).clamp(5, 3 * 3600);
        let fade_s = v["fade_s"].as_i64().unwrap_or(8).clamp(0, 30);
        let crossfader = v["crossfader"].as_i64().map(|c| c.clamp(0, 100));
        Ok(Step { deck, favorite, songs, color, effect, speed, fade_s, crossfader, next, after_s })
    }

    pub fn to_json(&self) -> Value {
        let songs: Vec<Value> = self.songs.iter().map(|s| json!({"url": s.url, "title": s.title})).collect();
        json!({"deck": self.deck, "favorite": self.favorite, "songs": songs, "color": self.color, "effect": self.effect, "speed": self.speed,
            "fade_s": self.fade_s, "crossfader": self.crossfader, "next": self.next, "after_s": self.after_s})
    }

    /// The decks it plays on.
    pub fn decks(&self) -> Vec<usize> {
        match self.deck.as_str() {
            "a" => vec![0],
            "b" => vec![1],
            _ => vec![0, 1],
        }
    }

    /// Where the crossfader goes: where the step says, else all to A, all to B, or the middle for both.
    pub fn crossfader(&self) -> i64 {
        self.crossfader.unwrap_or(match self.deck.as_str() {
            "a" => 0,
            "b" => 100,
            _ => 50,
        })
    }
}

impl Scenario {
    pub fn from_json(v: &Value) -> Result<Scenario> {
        let name: String = v["name"].as_str().map(str::trim).unwrap_or_default().chars().take(60).collect();
        if name.is_empty() {
            return Err(invalid("a scenario has a name"));
        }
        let steps = v["steps"].as_array().map(|s| s.iter().map(Step::from_json).collect::<Result<Vec<_>>>()).transpose()?.unwrap_or_default();
        if steps.is_empty() || steps.len() > MAX_STEPS {
            return Err(invalid(format!("from 1 to {MAX_STEPS} steps")));
        }
        Ok(Scenario { name, steps })
    }

    pub fn to_json(&self) -> Value {
        json!({"name": self.name, "steps": self.steps.iter().map(Step::to_json).collect::<Vec<_>>()})
    }
}

/// The scenarios kept.
pub fn book() -> Vec<Scenario> {
    host::store_get("scenarios")
        .and_then(|b| breezone_module_sdk::serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|s| Scenario::from_json(s).ok()).collect()))
        .unwrap_or_default()
}

fn save_book(list: &[Scenario]) {
    let v = Value::Array(list.iter().map(Scenario::to_json).collect());
    host::store_set("scenarios", Some(v.to_string().as_bytes()));
}

/// Adds a scenario, or replaces the one of the same name (or of its former name).
pub fn save(definition: &str, previous: Option<&str>) -> Result<()> {
    let v: Value = breezone_module_sdk::serde_json::from_str(definition).map_err(|e| invalid(format!("definition: {e}")))?;
    let s = Scenario::from_json(&v)?;
    let mut list = book();
    let at = list.iter().position(|x| x.name == s.name || previous.is_some_and(|p| p == x.name));
    if let Some(i) = at {
        list[i] = s;
    } else if list.len() >= MAX_SCENARIOS {
        return Err(invalid(format!("{MAX_SCENARIOS} scenarios at most")));
    } else {
        list.push(s);
    }
    save_book(&list);
    Ok(())
}

pub fn delete(name: &str) -> Result<()> {
    let mut list = book();
    let before = list.len();
    list.retain(|s| s.name != name);
    if list.len() == before {
        return Err(invalid(format!("no scenario « {name} »")));
    }
    save_book(&list);
    if running().is_some_and(|r| r.name == name) {
        set_running(None);
    }
    Ok(())
}

/// The scenario playing: its step, since when, the crossfade of the step, the track heard.
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub name: String,
    pub step: usize,
    pub started: i64,
    pub from: i64,
    pub target: i64,
    pub heard: Option<String>,
}

pub fn running() -> Option<Running> {
    let v: Value = host::store_get("running").and_then(|b| breezone_module_sdk::serde_json::from_slice(&b).ok())?;
    Some(Running {
        name: v["name"].as_str()?.to_string(),
        step: v["step"].as_u64()? as usize,
        started: v["started"].as_i64()?,
        from: v["from"].as_i64().unwrap_or(50),
        target: v["target"].as_i64().unwrap_or(50),
        heard: v["heard"].as_str().map(str::to_string),
    })
}

pub fn set_running(r: Option<&Running>) {
    let v = r.map(|r| json!({"name": r.name, "step": r.step, "started": r.started, "from": r.from, "target": r.target, "heard": r.heard}).to_string());
    host::store_set("running", v.as_deref().map(str::as_bytes));
}

/// Starts a step: its decks take its lights and its music, the crossfade toward them begins.
pub fn enter(t: &mut Table, sc: &Scenario, step: usize, speakers: &[Speaker]) -> Result<Running> {
    let s = sc.steps.get(step).ok_or_else(|| invalid(format!("no step {}", step + 1)))?;
    for deck in s.decks() {
        let d = &mut t.decks[deck];
        d.sync = true;
        d.light_color = s.color.clone();
        d.light_effect = s.effect.clone();
        d.light_speed = s.speed.clone();
    }
    Ambiance::save(t);
    for deck in s.decks() {
        let leader = Ambiance::group(t, deck, speakers)?;
        match &s.favorite {
            Some(f) => send(&leader, deck, "play_favorite", json!({"favorite": f}))?,
            None => {
                for (i, song) in s.songs.iter().enumerate() {
                    send(&leader, deck, if i == 0 { "play_url" } else { "queue_url" }, json!({"url": song.url, "title": song.title}))?;
                }
            }
        }
    }
    let r = Running { name: sc.name.clone(), step, started: host::now(), from: t.crossfader, target: s.crossfader(), heard: None };
    set_running(Some(&r));
    Ok(r)
}

/// Starts a scenario by its name, from a step (the first: 0).
pub fn run(t: &mut Table, name: &str, step: usize, speakers: &[Speaker]) -> Result<()> {
    let sc = book().into_iter().find(|s| s.name == name).ok_or_else(|| invalid(format!("no scenario « {name} »")))?;
    enter(t, &sc, step.min(sc.steps.len() - 1), speakers).map(|_| ())
}

/// Moves the scenario playing one step on (`1`) or back (`-1`); past its last step, it ends.
pub fn go(t: &mut Table, by: i64, speakers: &[Speaker]) -> Result<()> {
    let r = running().ok_or_else(|| invalid("no scenario plays"))?;
    let Some(sc) = book().into_iter().find(|s| s.name == r.name) else {
        set_running(None);
        return Ok(());
    };
    let to = r.step as i64 + by;
    if to >= sc.steps.len() as i64 {
        set_running(None);
        return Ok(());
    }
    enter(t, &sc, to.max(0) as usize, speakers).map(|_| ())
}

/// At each reading: the crossfade of the step goes on, and the step moves on when its time came.
pub fn tick(t: &mut Table, speakers: &[Speaker], now: i64) {
    let Some(mut r) = running() else { return };
    let Some(sc) = book().into_iter().find(|s| s.name == r.name) else {
        set_running(None);
        return;
    };
    let Some(step) = sc.steps.get(r.step) else {
        set_running(None);
        return;
    };
    let elapsed = (now - r.started).max(0);
    let at = if step.fade_s == 0 || elapsed >= step.fade_s { r.target } else { r.from + (r.target - r.from) * elapsed / step.fade_s };
    if at != t.crossfader {
        t.crossfader = at;
        Ambiance::save(t);
        let _ = Ambiance::apply_volumes(t, at, speakers, &mut HashMap::new());
    }
    let done = match step.next.as_str() {
        "after" => elapsed >= step.after_s,
        "end" => {
            let deck = step.decks()[0];
            let leader = t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id)).map(|s| s.on(deck));
            let leader = leader.as_ref();
            let title = leader.and_then(|l| l.state.get("title")?.as_str()).map(str::to_string);
            let playing = leader.and_then(|l| l.state.get("playing")?.as_bool()) == Some(true);
            if elapsed < SETTLE_S {
                false
            } else if r.heard.is_none() {
                if playing && title.is_some() {
                    r.heard = title;
                    set_running(Some(&r));
                }
                false
            } else {
                !playing || title != r.heard
            }
        }
        _ => false,
    };
    if !done {
        return;
    }
    if r.step + 1 >= sc.steps.len() {
        set_running(None);
    } else if let Err(e) = enter(t, &sc, r.step + 1, speakers) {
        host::log("warn", &format!("scenario « {} », step {}: {e:?}", sc.name, r.step + 2));
        set_running(None);
    }
}

/// What the table tells of its scenarios.
pub fn state(s: &mut Map<String, Value>, now: i64) {
    let list = book();
    s.insert("scenarios".into(), json!(list.iter().map(|x| x.name.as_str()).collect::<Vec<_>>()));
    s.insert("scenario_book".into(), json!(Value::Array(list.iter().map(Scenario::to_json).collect()).to_string()));
    if let Some(r) = running() {
        if let Some(sc) = list.iter().find(|x| x.name == r.name) {
            s.insert("scenario".into(), json!(r.name));
            s.insert("scenario_step".into(), json!(r.step + 1));
            s.insert("scenario_steps".into(), json!(sc.steps.len()));
            if let Some(step) = sc.steps.get(r.step).filter(|st| st.next == "after") {
                s.insert("scenario_next_in".into(), json!((step.after_s - (now - r.started)).max(0)));
            }
        }
    }
}
