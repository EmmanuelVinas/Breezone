//! Denon HEOS speakers, amplifiers, sound bars and the Denon and Marantz receivers with HEOS
//! built in, on the local network: the HEOS CLI on TCP port 1255, as `heos` (Home Assistant,
//! pyheos) speaks it. Any one of them answers for the whole HEOS system: each player is a device.
//!
//!   heos://player/get_players                        → payload [{name, pid, model, version, ip, serial}]
//!   heos://player/get_play_state?pid=…               → message "pid=…&state=play|pause|stop"
//!   heos://player/get_volume?pid=… / get_mute?pid=…  → message "pid=…&level=…" / "pid=…&state=on|off"
//!   heos://player/get_now_playing_media?pid=…        → payload {type: song|station, song, artist, album, station, mid}
//!   heos://group/get_groups                          → payload [{name, gid, players: [{name, pid, role}]}]
//!   heos://browse/browse?sid=1028                    → the HEOS favourites (when an account is signed in)
//!
//! Each answer is one JSON line ending in CRLF; the questions of a read go together on one
//! connection and their answers are read until the player falls silent. A browse may first answer
//! « command under process », then the result.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Found, ReadUntil, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;

const PORT: u16 = 1255;
const TIMEOUT_MS: u32 = 6000;
const QUIET_MS: u32 = 350;
/// The favourites (« HEOS Favorites ») are asked again after this long.
const FAVORITES_EVERY_S: i64 = 600;
const FAVORITES_SID: i64 = 1028;

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub pid: i64,
    pub name: String,
    pub model: String,
    pub version: String,
    pub ip: String,
    pub serial: Option<String>,
}

pub struct Heos {
    host: String,
    serial: Option<String>,
    players: RefCell<Option<Vec<Player>>>,
    favorites: RefCell<Option<(i64, Vec<String>)>>,
}

/// One answer of the CLI.
#[derive(Clone, Debug)]
pub struct Reply {
    pub command: String,
    pub ok: bool,
    pub message: HashMap<String, String>,
    pub payload: Value,
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%' && i + 2 < b.len()).then(|| std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        match hex {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `pid=1&state=play` as a map; a value may hold `%26`, `%3D` and `%25`.
pub fn message(m: &str) -> HashMap<String, String> {
    m.split('&').filter_map(|kv| kv.split_once('=').map(|(k, v)| (k.to_string(), decode(v)))).collect()
}

/// The answers in `data`, without the « under process » notices and the change events.
pub fn replies(data: &[u8]) -> Vec<Reply> {
    String::from_utf8_lossy(data)
        .split("\r\n")
        .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .filter_map(|v| {
            let h = &v["heos"];
            let command = h["command"].as_str()?.to_string();
            let raw = h["message"].as_str().unwrap_or("");
            if command.starts_with("event/") || raw.starts_with("command under process") {
                return None;
            }
            Some(Reply { command, ok: h["result"] == "success", message: message(raw), payload: v["payload"].clone() })
        })
        .collect()
}

pub fn players(payload: &Value) -> Vec<Player> {
    payload
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|p| {
                    Some(Player {
                        pid: p["pid"].as_i64()?,
                        name: p["name"].as_str().unwrap_or("HEOS").to_string(),
                        model: p["model"].as_str().unwrap_or("HEOS").to_string(),
                        version: p["version"].as_str().unwrap_or("").to_string(),
                        ip: p["ip"].as_str().unwrap_or("").to_string(),
                        serial: p["serial"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn failure(r: &Reply) -> Error {
    let text = r.message.get("text").cloned().unwrap_or_default();
    match r.message.get("eid").map(String::as_str) {
        // Not signed in to a HEOS account: the favourites need one.
        Some("8") | Some("14") => Error::Invalid("connectez un compte HEOS dans l'application HEOS pour ses favoris".into()),
        Some(eid) => Error::Unreachable(format!("HEOS refused {} ({eid} {text})", r.command)),
        None => Error::Unreachable(format!("HEOS refused {}", r.command)),
    }
}

impl Heos {
    fn url(&self) -> String {
        if self.host.contains(':') && !self.host.starts_with('[') {
            format!("tcp://{}", self.host)
        } else {
            format!("tcp://{}:{PORT}", self.host)
        }
    }

    /// Sends the commands together and gives back their answers.
    fn ask(&self, commands: &[String], quiet_ms: u32) -> Result<Vec<Reply>> {
        let data: String = commands.iter().map(|c| format!("heos://{c}\r\n")).collect();
        let answer = host::exchange(&self.url(), data.as_bytes(), ReadUntil::Idle(quiet_ms), TIMEOUT_MS).inspect_err(|_| {
            *self.players.borrow_mut() = None;
        })?;
        Ok(replies(&answer))
    }

    fn one(&self, command: &str) -> Result<Reply> {
        let name = command.split('?').next().unwrap_or(command);
        let r = self.ask(&[command.to_string()], QUIET_MS)?.into_iter().find(|r| r.command == name).ok_or_else(|| Error::Unreachable(format!("HEOS: no answer to {name}")))?;
        if !r.ok {
            return Err(failure(&r));
        }
        Ok(r)
    }

    fn players(&self) -> Result<Vec<Player>> {
        if let Some(p) = self.players.borrow().clone() {
            return Ok(p);
        }
        let r = self.one("player/get_players")?;
        let list = players(&r.payload);
        if list.is_empty() {
            return Err(Error::Unreachable(format!("{}: no HEOS player", self.host)));
        }
        if let Some(expected) = &self.serial {
            if !list.iter().any(|p| p.serial.as_ref() == Some(expected)) {
                return Err(Error::Unreachable(format!("{} is now another HEOS system: its address changed", self.host)));
            }
        }
        *self.players.borrow_mut() = Some(list.clone());
        Ok(list)
    }

    fn player(&self, reference: &str) -> Result<Player> {
        let pid: i64 = reference.strip_prefix("player").and_then(|p| p.parse().ok()).ok_or_else(|| Error::Unsupported(reference.to_string()))?;
        self.players()?.into_iter().find(|p| p.pid == pid).ok_or_else(|| Error::Invalid(format!("{reference}: no longer in the HEOS system")))
    }

    /// The HEOS favourites, asked again every ten minutes; none without a HEOS account.
    fn favorites(&self) -> Vec<String> {
        let now = host::now();
        if let Some((at, list)) = self.favorites.borrow().clone() {
            if now - at < FAVORITES_EVERY_S {
                return list;
            }
        }
        let list: Vec<String> = self
            .ask(&[format!("browse/browse?sid={FAVORITES_SID}")], 1500)
            .ok()
            .and_then(|rs| rs.into_iter().find(|r| r.command == "browse/browse" && r.ok))
            .and_then(|r| r.payload.as_array().map(|a| a.iter().filter_map(|f| f["name"].as_str().map(str::to_string)).collect()))
            .unwrap_or_default();
        *self.favorites.borrow_mut() = Some((now, list.clone()));
        list
    }

    /// The groups: for each player, its group's players (leader first).
    fn groups(replies: &[Reply]) -> Vec<Vec<(i64, bool)>> {
        replies
            .iter()
            .find(|r| r.command == "group/get_groups" && r.ok)
            .and_then(|r| r.payload.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|g| {
                let mut members: Vec<(i64, bool)> = g["players"].as_array().into_iter().flatten().filter_map(|p| Some((p["pid"].as_i64()?, p["role"] == "leader"))).collect();
                members.sort_by_key(|(_, leader)| !leader);
                members
            })
            .collect()
    }

    fn set_group(&self, pids: &[i64]) -> Result<()> {
        let list: Vec<String> = pids.iter().map(i64::to_string).collect();
        self.one(&format!("group/set_group?pid={}", list.join(",")))?;
        Ok(())
    }
}

fn source(now: &Value) -> Option<&'static str> {
    let mid = now["mid"].as_str().unwrap_or("");
    if mid.starts_with("inputs/") {
        return Some(if ["hdmi", "tv", "optical", "coax"].iter().any(|k| mid.contains(k)) { "tv" } else { "line_in" });
    }
    match now["type"].as_str()? {
        "station" => Some("radio"),
        "song" => Some("music"),
        _ => None,
    }
}

impl Driver for Heos {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("l'adresse d'un appareil HEOS est requise".into()))?;
        let serial = config["device_id"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        Ok(Heos { host: host.to_string(), serial, players: RefCell::default(), favorites: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let list = self.players()?;
        let here = list.iter().find(|p| p.ip == self.host).or(list.first()).cloned();
        Ok(Described {
            model: here.as_ref().map_or("HEOS".into(), |p| format!("Denon HEOS · {}", p.model)),
            firmware: here.as_ref().map(|p| p.version.clone()).filter(|v| !v.is_empty()),
            identity: here.and_then(|p| p.serial).map(|s| format!("heos-{s}")),
            devices: list.iter().map(|p| device(format!("player{}", p.pid), "speaker", &["media.player@1"], p.name.clone())).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let list = self.players()?;
        let mut commands = vec!["group/get_groups".to_string()];
        for p in &list {
            for c in ["get_play_state", "get_volume", "get_mute", "get_now_playing_media"] {
                commands.push(format!("player/{c}?pid={}", p.pid));
            }
        }
        let answers = self.ask(&commands, QUIET_MS)?;
        let groups = Self::groups(&answers);
        let favorites = self.favorites();
        let name = |pid: i64| list.iter().find(|p| p.pid == pid).map(|p| p.name.clone());
        let mut out = vec![];
        for p in &list {
            let pid = p.pid.to_string();
            let answer = |c: &str| answers.iter().find(|r| r.ok && r.command == format!("player/{c}") && r.message.get("pid") == Some(&pid));
            let mut s = State::new();
            s.insert("model".into(), json!(p.model));
            if let Some(r) = answer("get_play_state") {
                s.insert("playing".into(), json!(r.message.get("state").map(String::as_str) == Some("play")));
            }
            if let Some(v) = answer("get_volume").and_then(|r| r.message.get("level")?.parse::<i64>().ok()) {
                s.insert("volume".into(), json!(v.clamp(0, 100)));
            }
            if let Some(r) = answer("get_mute") {
                s.insert("muted".into(), json!(r.message.get("state").map(String::as_str) == Some("on")));
            }
            if let Some(now) = answer("get_now_playing_media").map(|r| &r.payload) {
                let text = |k: &str| now[k].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
                for (from, to) in [("song", "title"), ("artist", "artist"), ("album", "album")] {
                    if let Some(t) = text(from) {
                        s.insert(to.into(), json!(t));
                    }
                }
                if now["type"] == "station" {
                    if let Some(t) = text("station") {
                        s.insert("station".into(), json!(t));
                    }
                }
                if let Some(src) = source(now) {
                    s.insert("source".into(), json!(src));
                }
            }
            let group = groups.iter().find(|g| g.iter().any(|(m, _)| *m == p.pid));
            let others: Vec<String> = group.into_iter().flatten().filter(|(m, _)| *m != p.pid).filter_map(|(m, _)| name(*m)).collect();
            s.insert("grouped".into(), json!(!others.is_empty()));
            if !others.is_empty() {
                s.insert("group".into(), json!(others.join(", ")));
            }
            let speakers: Vec<String> = list.iter().filter(|o| o.pid != p.pid).map(|o| o.name.clone()).collect();
            if !speakers.is_empty() {
                s.insert("speakers".into(), json!(speakers));
            }
            if !favorites.is_empty() {
                s.insert("favorites".into(), json!(favorites));
            }
            out.push((format!("player{}", p.pid), s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != "media.player" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let p = self.player(reference)?;
        let pid = p.pid;
        match action {
            "set" => {
                let mut done = false;
                if let Some(v) = params.get("volume").and_then(Value::as_f64) {
                    self.one(&format!("player/set_volume?pid={pid}&level={}", (v.round() as i64).clamp(0, 100)))?;
                    done = true;
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    self.one(&format!("player/set_mute?pid={pid}&state={}", if m { "on" } else { "off" }))?;
                    done = true;
                }
                if let Some(play) = params.get("playing").and_then(Value::as_bool) {
                    self.one(&format!("player/set_play_state?pid={pid}&state={}", if play { "play" } else { "pause" }))?;
                    done = true;
                }
                if !done {
                    return Err(Error::Invalid("nothing to change".into()));
                }
            }
            "next" => drop(self.one(&format!("player/play_next?pid={pid}"))?),
            "previous" => drop(self.one(&format!("player/play_previous?pid={pid}"))?),
            "play_favorite" => {
                let wanted = params.get("favorite").and_then(Value::as_str).ok_or_else(|| Error::Invalid("favorite is required".into()))?;
                *self.favorites.borrow_mut() = None;
                let n = self.favorites().iter().position(|f| f == wanted).ok_or_else(|| Error::Invalid(format!("{wanted}: not a HEOS favourite")))?;
                self.one(&format!("browse/play_preset?pid={pid}&preset={}", n + 1))?;
            }
            "join" => {
                let wanted = params.get("speaker").and_then(Value::as_str).ok_or_else(|| Error::Invalid("speaker is required".into()))?;
                let other = self.players()?.into_iter().find(|o| o.name == wanted && o.pid != pid).ok_or_else(|| Error::Invalid(format!("{wanted}: not a HEOS player")))?;
                let groups = Self::groups(&self.ask(&["group/get_groups".to_string()], QUIET_MS)?);
                // Into the other's group, its leader first; out of its own.
                let mut pids: Vec<i64> =
                    groups.iter().find(|g| g.iter().any(|(m, _)| *m == other.pid)).map(|g| g.iter().map(|(m, _)| *m).collect()).unwrap_or_else(|| vec![other.pid]);
                pids.retain(|m| *m != pid);
                pids.push(pid);
                self.set_group(&pids)?;
            }
            "leave" => {
                let groups = Self::groups(&self.ask(&["group/get_groups".to_string()], QUIET_MS)?);
                let Some(g) = groups.iter().find(|g| g.iter().any(|(m, _)| *m == pid)) else {
                    return Ok(());
                };
                let rest: Vec<i64> = g.iter().map(|(m, _)| *m).filter(|m| *m != pid).collect();
                if g.first().map(|(m, _)| *m) == Some(pid) {
                    // The leader leaves: the group goes on under the next one.
                    self.set_group(&[pid])?;
                    if rest.len() > 1 {
                        self.set_group(&rest)?;
                    }
                } else {
                    self.set_group(&rest)?;
                }
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let url = if host_.contains(':') && !host_.starts_with('[') { format!("tcp://{host_}") } else { format!("tcp://{host_}:{PORT}") };
        let answer = host::exchange(&url, b"heos://player/get_players\r\n", ReadUntil::Idle(QUIET_MS), 2_500).ok()?;
        let list = players(&replies(&answer).into_iter().find(|r| r.command == "player/get_players" && r.ok)?.payload);
        let here = list.iter().find(|p| p.ip == host_).or(list.first())?;
        Some(Found {
            model: format!("Denon HEOS · {}", here.model),
            note: (list.len() > 1).then(|| format!("{} enceintes HEOS, ajoutées ensemble", list.len())),
            device_id: here.serial.clone(),
            firmware: Some(here.version.clone()).filter(|v| !v.is_empty()),
            ..Found::default()
        })
    }

    fn diagnostic(&self) -> Result<Value> {
        let list = self.players()?;
        Ok(json!({
            "players": list.iter().map(|p| json!({"pid": p.pid, "model": p.model, "version": p.version, "ip": p.ip})).collect::<Vec<_>>(),
            "favorites": self.favorites().len(),
        }))
    }
}

module!(Heos);
