//! The browsers that play music: a page of Breezone offers itself as a speaker (`media.player`),
//! through its WebSocket, and plays what it is told. Its commands come from anywhere (the ambience
//! table, the app, an automation, another browser): the server sends them on to the page, which
//! tells back what it plays. A browser may play several streams at once (`streams`), each with
//! its own music and volume: both decks of the table can then play on it.
//!
//! The devices live in one source of their own ([`PLAYER_DRIVER`]), made once and hidden from the
//! sources of the settings. A page closed takes its speaker away until it comes back (same id).

use crate::drivers::{Described, DeviceInfo, Driver, DriverError, DriverFuture, State};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::RwLock;

/// The driver of the source holding the browsers that play.
pub const PLAYER_DRIVER: &str = "breezone.player";

/// The most streams a browser may say it plays at once.
const MAX_STREAMS: i64 = 4;

#[derive(Debug)]
struct Player {
    name: String,
    streams: i64,
    state: State,
    /// The page's WebSocket: what it is told goes there.
    tx: UnboundedSender<Value>,
    /// The connection that offered it (a page reloaded replaces the one before).
    connection: u64,
}

#[derive(Debug, Default)]
pub struct WebPlayers {
    players: RwLock<BTreeMap<String, Player>>,
    next: AtomicU64,
}

/// An id a page may give itself: letters, digits and dashes, 8 to 64 of them.
pub fn valid_id(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

impl WebPlayers {
    /// A page offers itself as a speaker: its connection, to tell it apart from a page reloaded.
    pub async fn offer(&self, id: &str, name: &str, streams: i64, tx: UnboundedSender<Value>) -> u64 {
        let connection = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let mut players = self.players.write().await;
        let wanted: String = name.trim().chars().take(60).collect();
        let wanted = if wanted.is_empty() { "Navigateur".to_string() } else { wanted };
        // Two browsers of the same name are told apart by a number.
        let taken = |n: &str| players.iter().any(|(other, p)| other != id && p.name == n);
        let mut name = wanted.clone();
        let mut k = 2;
        while taken(&name) {
            name = format!("{wanted} {k}");
            k += 1;
        }
        // Another tab of the same browser played it: told to fall silent, its sound would go on unheld.
        if let Some(old) = players.get(id).filter(|old| !old.tx.same_channel(&tx)) {
            let _ = old.tx.send(json!({"type": "player_replaced", "player": id}));
        }
        let state = players.remove(id).map(|p| p.state).unwrap_or_default();
        players.insert(id.to_string(), Player { name, streams: streams.clamp(1, MAX_STREAMS), state, tx, connection });
        connection
    }

    /// What the page plays now (`media.player` fields; `streams` and `stream_states` are set here).
    /// A precise position is dated here, on the server's clock, as it comes.
    pub async fn told(&self, id: &str, connection: u64, mut state: State) -> bool {
        let mut players = self.players.write().await;
        let Some(p) = players.get_mut(id).filter(|p| p.connection == connection) else { return false };
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        date_position(&mut state, now_ms);
        if let Some(Value::Array(streams)) = state.get_mut("stream_states") {
            for s in streams.iter_mut().filter_map(Value::as_object_mut) {
                date_position(s, now_ms);
            }
        }
        p.state = state;
        true
    }

    /// The page is closed: its speaker goes, unless another connection offered it since.
    pub async fn leave(&self, id: &str, connection: u64) -> bool {
        let mut players = self.players.write().await;
        if players.get(id).is_some_and(|p| p.connection == connection) {
            players.remove(id);
            return true;
        }
        false
    }

    async fn describe(&self) -> Vec<DeviceInfo> {
        self.players
            .read()
            .await
            .iter()
            .map(|(id, p)| DeviceInfo { reference: id.clone(), kind: "media.player".into(), traits: vec!["media.player@1".into()], name: p.name.clone() })
            .collect()
    }

    async fn states(&self) -> HashMap<String, State> {
        self.players
            .read()
            .await
            .iter()
            .map(|(id, p)| {
                let mut s = p.state.clone();
                for (k, v) in [("playing", json!(false)), ("volume", json!(0))] {
                    s.entry(k).or_insert(v);
                }
                s.insert("streams".into(), json!(p.streams));
                s.insert("model".into(), json!("Navigateur"));
                (id.clone(), s)
            })
            .collect()
    }

    async fn send(&self, id: &str, action: &str, params: &State) -> Result<(), DriverError> {
        let players = self.players.read().await;
        let p = players.get(id).ok_or_else(|| DriverError::Unreachable("this browser is closed".into()))?;
        let stream = params.get("stream").and_then(Value::as_i64).unwrap_or(0);
        if !(0..p.streams).contains(&stream) {
            return Err(DriverError::Invalid(format!("`stream`: 0 to {}", p.streams - 1)));
        }
        p.tx.send(json!({"type": "player_act", "player": id, "action": action, "params": params})).map_err(|_| DriverError::Unreachable("this browser is closed".into()))
    }
}

/// `track_position_at`: when `track_position_ms` was told (none told, none dated).
fn date_position(state: &mut State, now_ms: i64) {
    if state.get("track_position_ms").is_some_and(Value::is_i64) {
        state.insert("track_position_at".into(), json!(now_ms));
    } else {
        state.remove("track_position_at");
    }
}

/// The driver of the source of the browsers.
pub struct WebPlayerDriver {
    pub players: std::sync::Arc<WebPlayers>,
}

impl Driver for WebPlayerDriver {
    fn describe(&self) -> DriverFuture<'_, Described> {
        Box::pin(async { Ok(Described { model: "Navigateurs".into(), firmware: None, devices: self.players.describe().await, identity: None }) })
    }

    fn read(&self) -> DriverFuture<'_, HashMap<String, State>> {
        Box::pin(async { Ok(self.players.states().await) })
    }

    fn act<'a>(&'a self, reference: &'a str, trait_name: &'a str, action: &'a str, params: &'a State) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            if trait_name != "media.player" {
                return Err(DriverError::Unsupported(format!("{trait_name}.{action}")));
            }
            if matches!(action, "play_favorite" | "join" | "leave") {
                return Err(DriverError::Unsupported(format!("a browser cannot {action}")));
            }
            self.players.send(reference, action, params).await
        })
    }

    fn describe_each_read(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_browser_offers_itself_tells_what_it_plays_and_is_told_what_to_play() {
        let players = WebPlayers::default();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let c = players.offer("browser-0001", "Navigateur · Mac", 2, tx.clone()).await;
        let (tx2, _rx2) = tokio::sync::mpsc::unbounded_channel();
        players.offer("browser-0002", "Navigateur · Mac", 9, tx2).await;
        let names: Vec<String> = players.describe().await.into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["Navigateur · Mac", "Navigateur · Mac 2"], "told apart");

        let mut state = State::new();
        state.insert("playing".into(), json!(true));
        state.insert("stream_states".into(), json!([{"track_position_ms": 1234}, {"playing": false}]));
        assert!(players.told("browser-0001", c, state).await);
        assert!(!players.told("browser-0001", c + 7, State::new()).await, "another connection");
        let states = players.states().await;
        assert_eq!((states["browser-0001"]["playing"].clone(), states["browser-0001"]["streams"].clone()), (json!(true), json!(2)));
        assert_eq!(states["browser-0002"]["streams"], json!(MAX_STREAMS));
        let streams = &states["browser-0001"]["stream_states"];
        assert!(streams[0]["track_position_at"].as_i64().is_some_and(|t| t > 1_700_000_000_000), "dated on the server's clock");
        assert!(streams[1].get("track_position_at").is_none());

        let driver = WebPlayerDriver { players: std::sync::Arc::new(players) };
        let mut params = State::new();
        params.insert("stream".into(), json!(1));
        params.insert("url".into(), json!("/media/a.mp3"));
        driver.act("browser-0001", "media.player", "play_url", &params).await.unwrap();
        let sent = rx.recv().await.unwrap();
        assert_eq!((sent["action"].clone(), sent["params"]["stream"].clone()), (json!("play_url"), json!(1)));
        params.insert("stream".into(), json!(2));
        assert!(driver.act("browser-0001", "media.player", "play_url", &params).await.is_err(), "two streams only");
        assert!(driver.act("browser-0001", "media.player", "play_favorite", &State::new()).await.is_err());

        assert!(!driver.players.leave("browser-0001", c + 1).await, "a page reloaded keeps it");
        assert!(driver.players.leave("browser-0001", c).await);
        assert!(driver.act("browser-0001", "media.player", "next", &State::new()).await.is_err(), "closed");
    }

    #[tokio::test]
    async fn another_tab_of_the_browser_takes_the_speaker_and_the_first_is_told() {
        let players = WebPlayers::default();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let first = players.offer("browser-0001", "Navigateur · Mac", 2, tx.clone()).await;
        players.offer("browser-0001", "Navigateur · Mac", 2, tx).await;
        assert!(rx.try_recv().is_err(), "the same page offering again is not replaced");

        let (tx2, mut rx2) = tokio::sync::mpsc::unbounded_channel();
        let second = players.offer("browser-0001", "Navigateur · Mac", 2, tx2).await;
        assert_eq!(rx.try_recv().unwrap(), json!({"type": "player_replaced", "player": "browser-0001"}));
        assert!(rx2.try_recv().is_err());
        assert_eq!(players.describe().await.len(), 1, "one speaker");
        assert!(!players.told("browser-0001", first, State::new()).await, "the first tab is no longer heard");
        assert!(players.told("browser-0001", second, State::new()).await);
    }

    #[test]
    fn ids() {
        assert!(valid_id("0f8e-4c1d-9a2b"));
        assert!(!valid_id("short"));
        assert!(!valid_id("no spaces in it"));
    }
}
