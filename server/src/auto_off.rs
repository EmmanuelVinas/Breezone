//! The safety stop of a plug: switched off after so many minutes on without a break (a heater
//! left on). Breezone watches it, not the plug: the time on counts from when Breezone saw it on
//! (after a restart, from the restart).

use crate::db;
use crate::devices::{self, ActionInput};
use crate::AppState;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::time::Duration;

/// When each watched plug was first seen on, in this run of the server.
#[derive(Default)]
pub struct Watch {
    on_since: HashMap<i64, i64>,
}

impl Watch {
    /// What the plug is now: whether it has been on for `minutes` without a break at `now`.
    pub fn due(&mut self, id: i64, on: bool, now: i64, minutes: i64) -> bool {
        if !on {
            self.on_since.remove(&id);
            return false;
        }
        let since = *self.on_since.entry(id).or_insert(now);
        now - since >= minutes * 60
    }

    /// Forgets the plugs no longer watched (and one just switched off, seen on again later).
    pub fn keep(&mut self, ids: &[i64]) {
        self.on_since.retain(|id, _| ids.contains(id));
    }

    fn forget(&mut self, id: i64) {
        self.on_since.remove(&id);
    }
}

async fn check(state: &AppState, watch: &mut Watch) -> anyhow::Result<()> {
    let watched = db::auto_off_devices(&state.db).await?;
    watch.keep(&watched.iter().map(|(id, _)| *id).collect::<Vec<_>>());
    let now = db::now();
    for (id, minutes) in watched {
        let Ok(Some(view)) = devices::get(state, id).await else { continue };
        let on = view.available && view.state.get("on") == Some(&Value::Bool(true));
        if !watch.due(id, on, now, minutes) {
            continue;
        }
        let mut params = Map::new();
        params.insert("on".into(), Value::Bool(false));
        let input = ActionInput { trait_name: "switch.relay".into(), action: "set".into(), params };
        match devices::apply(state, &view, &input, "Arrêt de sécurité").await {
            Ok(()) => watch.forget(id),
            Err(e) => tracing::warn!("safety stop of device {id}: {}", e.message.en),
        }
    }
    Ok(())
}

pub async fn run_loop(state: AppState) {
    let mut ticker = tokio::time::interval(Duration::from_secs(30));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut watch = Watch::default();
    loop {
        ticker.tick().await;
        if let Err(e) = check(&state, &mut watch).await {
            tracing::error!("safety stops: {e:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plug_goes_off_after_its_time_on_without_a_break() {
        let mut w = Watch::default();
        assert!(!w.due(1, true, 1_000, 30));
        assert!(!w.due(1, true, 1_000 + 29 * 60, 30));
        assert!(w.due(1, true, 1_000 + 30 * 60, 30));
        // Switched off then on again: the count starts over.
        assert!(!w.due(1, false, 3_000, 30));
        assert!(!w.due(1, true, 3_100, 30));
        assert!(!w.due(1, true, 3_100 + 29 * 60, 30));
        // Off: never due.
        assert!(!w.due(2, false, 9_999_999, 1));
    }

    #[test]
    fn a_plug_no_longer_watched_is_forgotten() {
        let mut w = Watch::default();
        w.due(1, true, 0, 10);
        w.due(2, true, 0, 10);
        w.keep(&[2]);
        // Watched again later: counted from then.
        assert!(!w.due(1, true, 10 * 60, 10));
        assert!(w.due(2, true, 10 * 60, 10));
    }
}
