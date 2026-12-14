//! Scenarios: steps played one after the other on the decks. Each step says where (deck A, B, or
//! both with the same music), what (a Sonos favourite, or songs Breezone serves), the colours of
//! the lights (one, or several mixed over them) and their effect, the crossfade to it, where the
//! crossfader stops (all to its deck by default, the middle to keep the other deck heard), and when the next step comes (by hand, after a time, at
//! the end of the track, or when the track reaches a point: `at`). A step's track may start further
//! in (`start_s`, on a downbeat), at its own speed (`rate`) and its own volume (`volume`, to even
//! out the loudness of the tracks). The table plays them itself, page
//! closed: its reading, every second, moves the crossfader and moves on.
//!
//! Paused (the bar's button, or a deck paused by hand), the decks stop and the steps wait; played
//! again, all goes on from there.
//!
//! Mixed like a DJ: when a step comes `at` a point of its track and the next one plays on the other
//! deck of the same speaker of several streams (a browser), that track is sent ahead, once the
//! crossfade is over, to start exactly when the other reaches the point, the browser fading from
//! one to the other itself: both run on the beat.

use super::*;

/// The most scenarios kept, and steps in one.
pub const MAX_SCENARIOS: usize = 50;
pub const MAX_STEPS: usize = 20;
/// A step that ends with its track waits this long before listening for the end: the speaker may
/// still tell the track before.
const SETTLE_S: i64 = 8;
/// A track sent ahead that has not started that long after its point is played again.
const LATE_MS: i64 = 3000;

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
    /// Other colours, mixed over the lights with the first.
    pub colors: Vec<String>,
    pub effect: String,
    pub speed: String,
    /// The crossfade to this step, in seconds.
    pub fade_s: i64,
    /// Where the crossfader stops, 0 (A) … 100 (B); none: all to the step's deck.
    pub crossfader: Option<i64>,
    /// "manual" | "after" | "end" | "at"
    pub next: String,
    pub after_s: i64,
    /// Where its track starts (ms).
    pub start_ms: i64,
    /// The speed of its track (%): none, as it is.
    pub rate: Option<i64>,
    /// `at`: the point of its track where the next step comes in (ms).
    pub at_ms: i64,
    /// The volume of its decks (%), to even out tracks louder or softer than the others.
    pub volume: Option<i64>,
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
        let colors: Vec<String> = v["colors"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).map(|c| c.trim().to_lowercase()).collect();
        if colors.len() > MAX_COLORS || colors.iter().any(|c| c.is_empty() || !hex_color(c)) {
            return Err(invalid(format!("`colors`: up to {MAX_COLORS} more #rrggbb")));
        }
        let effect = Some(text("effect")).filter(|e| !e.is_empty()).unwrap_or_else(|| "fixed".into());
        let speed = Some(text("speed")).filter(|e| !e.is_empty()).unwrap_or_else(|| "medium".into());
        if !EFFECTS.contains(&effect.as_str()) || !SPEEDS.contains(&speed.as_str()) {
            return Err(invalid("`effect` or `speed`: unknown"));
        }
        let next = Some(text("next")).filter(|e| !e.is_empty()).unwrap_or_else(|| "manual".into());
        if !["manual", "after", "end", "at"].contains(&next.as_str()) {
            return Err(invalid("`next`: manual, after, end or at"));
        }
        let after_s = v["after_s"].as_i64().unwrap_or(180).clamp(5, 3 * 3600);
        let fade_s = v["fade_s"].as_i64().unwrap_or(8).clamp(0, 60);
        let crossfader = v["crossfader"].as_i64().map(|c| c.clamp(0, 100));
        let ms = |k: &str| v[k].as_f64().map_or(0, |s| (s * 1000.0).round() as i64).clamp(0, 3 * 3600 * 1000);
        let (start_ms, at_ms) = (ms("start_s"), ms("at_s"));
        if next == "at" && at_ms <= start_ms {
            return Err(invalid("`at_s`: a point of the track after `start_s`"));
        }
        let rate = v["rate"].as_i64().map(|r| r.clamp(25, 300)).filter(|r| *r != 100);
        let volume = v["volume"].as_i64().map(|r| r.clamp(0, 100));
        Ok(Step { deck, favorite, songs, color, colors, effect, speed, fade_s, crossfader, next, after_s, start_ms, rate, at_ms, volume })
    }

    pub fn to_json(&self) -> Value {
        let songs: Vec<Value> = self.songs.iter().map(|s| json!({"url": s.url, "title": s.title})).collect();
        let mut v = json!({"deck": self.deck, "favorite": self.favorite, "songs": songs, "color": self.color, "effect": self.effect, "speed": self.speed,
            "fade_s": self.fade_s, "crossfader": self.crossfader, "next": self.next, "after_s": self.after_s});
        if self.start_ms > 0 {
            v["start_s"] = json!(self.start_ms as f64 / 1000.0);
        }
        if self.next == "at" {
            v["at_s"] = json!(self.at_ms as f64 / 1000.0);
        }
        if let Some(r) = self.rate {
            v["rate"] = json!(r);
        }
        if let Some(r) = self.volume {
            v["volume"] = json!(r);
        }
        if !self.colors.is_empty() {
            v["colors"] = json!(self.colors);
        }
        v
    }

    /// How its first song is played: from where, at what speed (a speaker of several streams; any
    /// other is sent to the point after).
    fn play_params(&self, song: &Song, shared: bool) -> Value {
        let mut p = json!({"url": song.url, "title": song.title});
        if shared {
            p["rate"] = json!(self.rate.unwrap_or(100));
            if self.start_ms > 0 {
                p["start_ms"] = json!(self.start_ms);
            }
        }
        p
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
    /// The next step's track is sent ahead, to start on the point of this one.
    pub armed: bool,
    /// Paused since then: the steps wait, and the decks then playing (`held`) play again on resume.
    pub paused: Option<i64>,
    pub held: Vec<usize>,
    /// When it was last played on after a pause: the speakers take a moment to tell it.
    pub resumed: i64,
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
        armed: v["armed"].as_bool().unwrap_or(false),
        paused: v["paused"].as_i64(),
        held: v["held"].as_array().into_iter().flatten().filter_map(Value::as_u64).map(|d| d as usize).filter(|d| *d < 2).collect(),
        resumed: v["resumed"].as_i64().unwrap_or(0),
    })
}

pub fn set_running(r: Option<&Running>) {
    let v = r.map(|r| json!({"name": r.name, "step": r.step, "started": r.started, "from": r.from, "target": r.target, "heard": r.heard, "armed": r.armed, "paused": r.paused, "held": r.held, "resumed": r.resumed}).to_string());
    host::store_set("running", v.as_deref().map(str::as_bytes));
}

/// Starts a step: its decks take its lights and its music (but the track sent ahead: `armed`,
/// only the rest is queued), the crossfade toward them begins.
pub fn enter(t: &mut Table, sc: &Scenario, step: usize, speakers: &[Speaker], armed: bool) -> Result<Running> {
    let s = sc.steps.get(step).ok_or_else(|| invalid(format!("no step {}", step + 1)))?;
    for deck in s.decks() {
        let d = &mut t.decks[deck];
        d.sync = true;
        d.light_color = s.color.clone();
        d.light_colors = s.colors.clone();
        d.light_effect = s.effect.clone();
        d.light_speed = s.speed.clone();
        if let Some(v) = s.volume {
            d.volume = v;
        }
    }
    // Out of silence on a speaker of several streams, its track rises on its own over the fade:
    // the crossfader is where the step leaves it from the start.
    let rise = !armed && s.fade_s > 0 && s.favorite.is_none() && !(0..2).any(|d| playing(t, d, speakers)) && s.decks().iter().all(|d| leads_shared(t, *d, speakers));
    if rise {
        t.crossfader = s.crossfader();
    }
    Ambiance::save(t);
    // A track sent ahead came in at its volume already; any other takes it now.
    if (s.volume.is_some() || rise) && !armed {
        let _ = Ambiance::apply_volumes(t, t.crossfader, speakers, &mut HashMap::new());
    }
    for deck in s.decks() {
        let leader = Ambiance::group(t, deck, speakers)?;
        match &s.favorite {
            Some(f) => send(&leader, deck, "play_favorite", json!({"favorite": f}))?,
            None => {
                for (i, song) in s.songs.iter().enumerate() {
                    if i == 0 && armed {
                        continue;
                    }
                    if i == 0 {
                        let mut p = s.play_params(song, leader.shared());
                        if rise {
                            p["fade_ms"] = json!(s.fade_s * 1000);
                        }
                        send(&leader, deck, "play_url", p)?;
                        if !leader.shared() && s.start_ms > 0 {
                            let _ = send(&leader, deck, "seek", json!({"position": s.start_ms / 1000}));
                        }
                    } else {
                        send(&leader, deck, "queue_url", json!({"url": song.url, "title": song.title}))?;
                    }
                }
            }
        }
    }
    // A track sent ahead faded in on its own: the crossfader is already where the step leaves it.
    if armed {
        t.crossfader = s.crossfader();
        Ambiance::save(t);
    }
    let r = Running {
        name: sc.name.clone(),
        step,
        started: host::now(),
        from: t.crossfader,
        target: s.crossfader(),
        heard: None,
        armed: false,
        paused: None,
        held: vec![],
        resumed: 0,
    };
    set_running(Some(&r));
    Ok(r)
}

/// Sends the next step's track ahead, when it can start on the point of this one: this step comes
/// `at` a point, the next plays songs on the other deck only, and both decks play on the same
/// speaker of several streams. True when sent.
fn arm(t: &Table, step: &Step, next: Option<&Step>, speakers: &[Speaker]) -> bool {
    let (decks, next_decks) = (step.decks(), next.map(Step::decks).unwrap_or_default());
    let (Some(next), [from], [to]) = (next, decks.as_slice(), next_decks.as_slice()) else { return false };
    let Some(song) = next.songs.first().filter(|_| next.favorite.is_none()) else { return false };
    let leader = |deck: usize| t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id && s.available));
    let (Some(a), Some(b)) = (leader(*from), leader(*to)) else { return false };
    if step.next != "at" || from == to || a.id != b.id || !a.shared() {
        return false;
    }
    let mut p = next.play_params(song, true);
    p["sync_stream"] = json!(from);
    p["sync_at_ms"] = json!(step.at_ms);
    // The browser fades from one to the other itself, on the point, to where the next step leaves
    // the crossfader.
    let mut ahead = t.clone();
    for deck in next.decks() {
        if let Some(v) = next.volume {
            ahead.decks[deck].volume = v;
        }
    }
    let volumes = ahead.volumes(next.crossfader());
    let volume = |deck: usize| volumes.iter().find(|(id, d, _)| *id == a.id && *d == deck).map(|(_, _, v)| *v);
    if let (Some(to_v), Some(from_v)) = (volume(*to), volume(*from)) {
        p["fade_ms"] = json!(next.fade_s * 1000);
        p["volume"] = json!(to_v);
        p["other_volume"] = json!(from_v);
    }
    let mut sent = send(&b.on(*to), *to, "play_url", p.clone());
    // An older server takes a fade of 30 s at most.
    if sent.as_ref().is_err_and(|e| format!("{e:?}").contains("fade_ms")) && next.fade_s > 30 {
        p["fade_ms"] = json!(30_000);
        sent = send(&b.on(*to), *to, "play_url", p);
    }
    sent.inspect_err(|e| host::log("warn", &format!("the next track, sent ahead: {e:?}"))).is_ok()
}

/// Starts a scenario by its name, from a step (the first: 0).
pub fn run(t: &mut Table, name: &str, step: usize, speakers: &[Speaker]) -> Result<()> {
    let sc = book().into_iter().find(|s| s.name == name).ok_or_else(|| invalid(format!("no scenario « {name} »")))?;
    enter(t, &sc, step.min(sc.steps.len() - 1), speakers, false).map(|_| ())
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
    enter(t, &sc, to.max(0) as usize, speakers, false).map(|_| ())
}

/// Whether the track of the next step, sent ahead, started: playing, and past where it waited (a
/// browser may tell a title waiting as playing).
fn next_started(t: &Table, next: &Step, speakers: &[Speaker], now: i64) -> bool {
    let Some(song) = next.songs.first() else { return false };
    let deck = next.decks()[0];
    t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id)).map(|s| s.on(deck)).is_some_and(|l| {
        l.state.get("playing").and_then(Value::as_bool) == Some(true)
            && l.state.get("title").and_then(Value::as_str) == Some(song.title.as_str())
            && l.position_at(now * 1000).is_none_or(|p| p > next.start_ms + 200)
    })
}

/// Is a deck led by a speaker of several streams (a browser, which fades a track in by itself).
fn leads_shared(t: &Table, deck: usize, speakers: &[Speaker]) -> bool {
    t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id)).is_some_and(Speaker::shared)
}

/// Is a deck playing, as its leader tells.
fn playing(t: &Table, deck: usize, speakers: &[Speaker]) -> bool {
    t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id)).and_then(|s| s.on(deck).state.get("playing")?.as_bool()) == Some(true)
}

/// Pauses the scenario playing: its decks pause, its steps wait. `held`: the decks to play again
/// on resume (none given: those playing now).
pub fn pause(t: &mut Table, speakers: &[Speaker], held: Option<Vec<usize>>) -> Result<()> {
    let mut r = running().ok_or_else(|| invalid("no scenario plays"))?;
    if r.paused.is_some() {
        return Ok(());
    }
    // The track sent ahead already came in: its step first, so as to resume there.
    if r.armed {
        let sc = book().into_iter().find(|s| s.name == r.name);
        if let Some(sc) = sc.filter(|sc| sc.steps.get(r.step + 1).is_some_and(|n| next_started(t, n, speakers, host::now()))) {
            r = enter(t, &sc, r.step + 1, speakers, true)?;
        }
    }
    r.held = held.unwrap_or_else(|| (0..2).filter(|d| playing(t, *d, speakers)).collect());
    r.paused = Some(host::now());
    // The track sent ahead goes with the pause: it is sent again after.
    r.armed = false;
    set_running(Some(&r));
    stop_decks(t, speakers);
    Ok(())
}

/// Plays the scenario paused on: its decks again, its steps from where they were.
pub fn resume(t: &Table, speakers: &[Speaker]) -> Result<()> {
    let mut r = running().ok_or_else(|| invalid("no scenario plays"))?;
    let Some(since) = r.paused.take() else { return Ok(()) };
    r.started += (host::now() - since).max(0);
    r.resumed = host::now();
    let held = std::mem::take(&mut r.held);
    set_running(Some(&r));
    for deck in held {
        let leader = Ambiance::group(t, deck, speakers)?;
        send(&leader, deck, "set", json!({"playing": true}))?;
    }
    Ok(())
}

/// Every deck pauses (one that cannot is no reason to keep the other playing).
pub fn stop_decks(t: &Table, speakers: &[Speaker]) {
    for (deck, d) in t.decks.iter().enumerate() {
        if let Some(leader) = d.zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id && s.available)) {
            if let Err(e) = send(&leader.on(deck), deck, "set", json!({"playing": false})) {
                host::log("warn", &format!("deck {deck}: {e:?}"));
            }
        }
    }
}

/// Whether where a leader is in its track was told since `since` (s): not what it played before the
/// step (a track played before to its end would bring the next step at once). Told by a browser to
/// the millisecond and dated; else, once the step settled.
fn told_since(leader: &Speaker, since: i64, settled: bool) -> bool {
    match leader.state.get("track_position_at").and_then(Value::as_i64) {
        Some(at) => at >= since * 1000,
        None => settled,
    }
}

/// Whether the track of a leader came to its end (or it cannot tell): a pause, else.
fn ended(leader: &Speaker, now: i64) -> bool {
    let duration = leader.state.get("track_duration").and_then(Value::as_i64).filter(|d| *d > 0);
    match (leader.position_at(now * 1000), duration) {
        (Some(p), Some(d)) => p >= d * 1000 - 3000,
        _ => true,
    }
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
    if r.paused.is_some() {
        return;
    }
    let elapsed = (now - r.started).max(0);
    // A deck seen stopped right after a step or a resume may not have told it plays yet.
    let settled = elapsed >= SETTLE_S && now - r.resumed >= SETTLE_S;
    let at = if step.fade_s == 0 || elapsed >= step.fade_s { r.target } else { r.from + (r.target - r.from) * elapsed / step.fade_s };
    if at != t.crossfader {
        t.crossfader = at;
        Ambiance::save(t);
        let _ = Ambiance::apply_volumes(t, at, speakers, &mut HashMap::new());
    }
    let next = sc.steps.get(r.step + 1);
    // Sent ahead once the crossfade to this step is over (the other deck is no longer heard).
    if step.next == "at" && !r.armed && elapsed > step.fade_s && arm(t, step, next, speakers) {
        r.armed = true;
        set_running(Some(&r));
    }
    let done = match step.next.as_str() {
        "after" => elapsed >= step.after_s,
        "at" => {
            let on = |deck: usize| t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id)).map(|s| s.on(deck));
            let leader = on(step.decks()[0]);
            let at = leader.as_ref().filter(|l| told_since(l, r.started, settled)).and_then(|l| l.position_at(now * 1000));
            let stopped = settled && leader.as_ref().and_then(|l| l.state.get("playing")?.as_bool()) != Some(true);
            // Paused before its point (by hand, or from elsewhere): the scenario pauses with it.
            if stopped && leader.as_ref().is_some_and(|l| !ended(l, now)) {
                let _ = pause(t, speakers, Some(step.decks()));
                return;
            }
            if r.armed {
                // The track sent ahead started: the next step is there (else, a little after the
                // point, it is played as any other).
                let started = next.is_some_and(|n| next_started(t, n, speakers, now));
                if !started && at.is_some_and(|p| p >= step.at_ms + LATE_MS) {
                    r.armed = false;
                }
                started || stopped || !r.armed
            } else {
                stopped || at.is_some_and(|p| p >= step.at_ms)
            }
        }
        "end" => {
            let deck = step.decks()[0];
            let leader = t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id)).map(|s| s.on(deck));
            let leader = leader.as_ref();
            let title = leader.and_then(|l| l.state.get("title")?.as_str()).map(str::to_string);
            let playing = leader.and_then(|l| l.state.get("playing")?.as_bool()) == Some(true);
            if !settled {
                false
            } else if r.heard.is_none() {
                if playing && title.is_some() {
                    r.heard = title;
                    set_running(Some(&r));
                }
                false
            } else if !playing && title == r.heard && leader.is_some_and(|l| !ended(l, now)) {
                let _ = pause(t, speakers, Some(vec![deck]));
                return;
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
    } else if let Err(e) = enter(t, &sc, r.step + 1, speakers, r.armed) {
        host::log("warn", &format!("scenario « {} », step {}: {e:?}", sc.name, r.step + 2));
        set_running(None);
    }
}

/// Where the track of the step playing is now (ms), for a step that comes `at` a point.
pub fn position(t: &Table, speakers: &[Speaker], now: i64) -> Option<i64> {
    let r = running()?;
    let step = book().into_iter().find(|s| s.name == r.name)?.steps.into_iter().nth(r.step)?;
    let deck = step.decks()[0];
    let leader = t.decks[deck].zone.first().and_then(|id| speakers.iter().find(|s| s.id == *id))?.on(deck);
    leader.position_at(now * 1000)
}

/// What the table tells of its scenarios (`position`: where the track of the step playing is, ms).
pub fn state(s: &mut Map<String, Value>, now: i64, position: Option<i64>) {
    let list = book();
    s.insert("scenarios".into(), json!(list.iter().map(|x| x.name.as_str()).collect::<Vec<_>>()));
    s.insert("scenario_book".into(), json!(Value::Array(list.iter().map(Scenario::to_json).collect()).to_string()));
    if let Some(r) = running() {
        if let Some(sc) = list.iter().find(|x| x.name == r.name) {
            s.insert("scenario".into(), json!(r.name));
            s.insert("scenario_step".into(), json!(r.step + 1));
            s.insert("scenario_steps".into(), json!(sc.steps.len()));
            s.insert("scenario_paused".into(), json!(r.paused.is_some()));
            if let Some(step) = sc.steps.get(r.step).filter(|st| st.next == "after") {
                s.insert("scenario_next_in".into(), json!((step.after_s - (now - r.started)).max(0)));
            }
            if let (Some(step), Some(p)) = (sc.steps.get(r.step).filter(|st| st.next == "at"), position) {
                s.insert("scenario_next_in".into(), json!(((step.at_ms - p) / 1000).max(0)));
            }
        }
    }
}
