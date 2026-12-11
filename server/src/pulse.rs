//! A light set for a moment ("rouge pendant 50 ms, puis comme avant"): Breezone notes how the
//! light was, applies the setting, then puts the light back (or switches it off) once the moment
//! is over. Set again before the end, the moment starts over and the light still goes back to how
//! it was before the first one: pressing a pad in rhythm flashes, then everything comes back.

use crate::devices::{self, ActionInput};
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// The shortest moment: a flash.
pub const MIN_MS: i64 = 50;
/// The longest moment: an hour.
pub const MAX_MS: i64 = 3_600_000;
/// The shortest moment of a light that does not tell its own (`flash_min_ms` of its state).
pub const DEFAULT_SHORTEST_MS: i64 = 1_000;

/// What a light does once its moment is over.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Then {
    /// Back as it was before.
    #[default]
    Restore,
    /// Switched off.
    Off,
}

/// The lights in the middle of a moment: how each was before, and which moment is the last.
#[derive(Default)]
pub struct Pulses {
    held: Mutex<HashMap<i64, Held>>,
    next: AtomicU64,
}

struct Held {
    before: Map<String, Value>,
    moment: u64,
}

impl Pulses {
    pub fn new() -> std::sync::Arc<Pulses> {
        std::sync::Arc::new(Pulses::default())
    }

    /// Starts a moment on a light: returns its number, and keeps how the light was before the
    /// first moment still under way.
    fn start(&self, device_id: i64, before: Map<String, Value>) -> u64 {
        let moment = self.next.fetch_add(1, Ordering::Relaxed);
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        let before = held.remove(&device_id).map_or(before, |h| h.before);
        held.insert(device_id, Held { before, moment });
        moment
    }

    /// Ends a moment: how the light was before, when no later moment took over.
    fn end(&self, device_id: i64, moment: u64) -> Option<Map<String, Value>> {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        match held.get(&device_id) {
            Some(h) if h.moment == moment => held.remove(&device_id).map(|h| h.before),
            _ => None,
        }
    }
}

/// Whether an action may last a moment: setting a light.
pub fn holds(trait_name: &str, action: &str) -> bool {
    trait_name == "light" && action == "set"
}

/// Checks a moment asked for an action: only a light, within 50 ms … 1 h.
pub fn check(trait_name: &str, action: &str, for_ms: Option<i64>, then: Option<Then>) -> ApiResult<()> {
    match for_ms {
        None if then.is_some() => Err(ApiError::bad_request("`then` va avec une durée (`for_ms`)")),
        None => Ok(()),
        Some(_) if !holds(trait_name, action) => Err(ApiError::bad_request("seul le réglage d'une lumière peut durer un moment")),
        Some(ms) if !(MIN_MS..=MAX_MS).contains(&ms) => Err(ApiError::bad_request("durée entre 50 ms et 1 h")),
        Some(_) => Ok(()),
    }
}

/// The shortest moment a light holds, as its state tells (1 s when it tells nothing).
pub fn shortest_ms(state: &Value) -> i64 {
    state["flash_min_ms"].as_i64().unwrap_or(DEFAULT_SHORTEST_MS).clamp(MIN_MS, MAX_MS)
}

/// What sets a light back as its state shows it.
pub fn restore_params(state: &Value) -> Map<String, Value> {
    let mut p = Map::new();
    if state["on"].as_bool() != Some(true) {
        p.insert("on".into(), json!(false));
        return p;
    }
    p.insert("on".into(), json!(true));
    if let Some(b) = state["brightness"].as_i64() {
        p.insert("brightness".into(), json!(b.clamp(1, 100)));
    }
    let white = state["mode"] == "white" || state.get("color").is_none();
    match (white, state["color"].as_str(), state["color_temp"].as_i64()) {
        (false, Some(c), _) => {
            p.insert("color".into(), json!(c));
        }
        (_, _, Some(k)) => {
            p.insert("color_temp".into(), json!(k.clamp(1500, 9000)));
        }
        (_, Some(c), None) => {
            p.insert("color".into(), json!(c));
        }
        _ => {}
    }
    p
}

/// A moment shorter than a second changes the light at once, without the fade of the light.
fn sharp(params: &mut Map<String, Value>, ms: i64) {
    if ms < 1_000 {
        params.entry("transition_ms").or_insert(json!(0));
    }
}

/// Sets a light for a moment, then puts it back (`Restore`) or switches it off (`Off`). A moment
/// shorter than the light holds lasts what it holds. Returns once the light is set.
pub async fn act(state: &AppState, device_id: i64, input: &ActionInput, for_ms: i64, then: Then, actor: &str) -> ApiResult<()> {
    let view = devices::get(state, device_id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    devices::check_action(&view, input)?;
    let ms = for_ms.clamp(MIN_MS, MAX_MS).max(shortest_ms(&view.state));
    let moment = state.pulses.start(device_id, restore_params(&view.state));
    let mut now = input.clone();
    sharp(&mut now.params, ms);
    if let Err(e) = devices::apply(state, &view, &now, actor).await {
        state.pulses.end(device_id, moment);
        return Err(e);
    }
    let (state, actor) = (state.clone(), actor.to_string());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(ms as u64)).await;
        let Some(before) = state.pulses.end(device_id, moment) else { return };
        let mut params = match then {
            Then::Restore => before,
            Then::Off => Map::from_iter([("on".to_string(), json!(false))]),
        };
        sharp(&mut params, ms);
        let back = ActionInput { trait_name: "light".into(), action: "set".into(), params };
        if let Err(e) = devices::act(&state, device_id, &back, &actor).await {
            tracing::warn!("light {device_id}: cannot put it back after its moment: {}", e.message.en);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_goes_back_as_it_was() {
        assert_eq!(Value::Object(restore_params(&json!({"on": false, "brightness": 40, "color": "#ff0000"}))), json!({"on": false}));
        assert_eq!(
            Value::Object(restore_params(&json!({"on": true, "brightness": 40, "color": "#ff0000", "color_temp": 2700, "mode": "color"}))),
            json!({"on": true, "brightness": 40, "color": "#ff0000"})
        );
        assert_eq!(
            Value::Object(restore_params(&json!({"on": true, "brightness": 80, "color": "#ffd2a0", "color_temp": 2700, "mode": "white"}))),
            json!({"on": true, "brightness": 80, "color_temp": 2700})
        );
        assert_eq!(Value::Object(restore_params(&json!({"on": true, "brightness": 100}))), json!({"on": true, "brightness": 100}), "a dimmable light");
    }

    #[test]
    fn a_light_holds_what_it_tells() {
        assert_eq!(shortest_ms(&json!({"on": true})), DEFAULT_SHORTEST_MS);
        assert_eq!(shortest_ms(&json!({"flash_min_ms": 50})), 50);
        assert_eq!(shortest_ms(&json!({"flash_min_ms": 1})), MIN_MS);
    }

    #[test]
    fn only_a_light_lasts_a_moment() {
        assert!(check("light", "set", Some(50), Some(Then::Off)).is_ok());
        assert!(check("light", "set", None, None).is_ok());
        assert!(check("light", "set", Some(49), None).is_err());
        assert!(check("light", "set", Some(MAX_MS + 1), None).is_err());
        assert!(check("cover.position", "set", Some(1_000), None).is_err());
        assert!(check("light", "set", None, Some(Then::Restore)).is_err(), "then without a moment");
    }

    #[test]
    fn a_moment_set_again_keeps_the_light_from_before_the_first() {
        let pulses = Pulses::default();
        let before = Map::from_iter([("on".to_string(), json!(false))]);
        let first = pulses.start(7, before.clone());
        let second = pulses.start(7, Map::from_iter([("color".to_string(), json!("#ff0000"))]));
        assert_eq!(pulses.end(7, first), None, "a later moment took over");
        assert_eq!(pulses.end(7, second), Some(before));
        assert_eq!(pulses.end(7, second), None);
    }
}
