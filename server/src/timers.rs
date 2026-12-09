//! Timers ("minuteries"): one thing to run later, once — a command on a zone, a group, an
//! installation or everything ("in 2 hours, switch the first floor off"), an action of a device
//! of any module, or a scene. Also used for the delayed actions of routines. Run by the server;
//! the target is resolved when the timer fires, so a group or an installation includes the zones
//! it has at that moment, and a scene runs as it is then.

use crate::db::{self, Db};
use crate::error::{ApiError, ApiResult};
use crate::hub::{Hub, InstallationView, ZoneCommand};
use crate::i18n::Text;
use crate::routines::{run_actions, Action, ActionResult};
use crate::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::time::Duration;

/// Longest delay: one week.
pub const MAX_DELAY_MINUTES: i64 = 7 * 24 * 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    Zone {
        installation_id: i64,
        system_id: i64,
        zone_id: i64,
    },
    Group {
        installation_id: i64,
        group: String,
    },
    Installation {
        installation_id: i64,
    },
    All,
    /// An action of a device (its command is then empty).
    Device {
        device_id: i64,
        #[serde(rename = "trait")]
        trait_name: String,
        action: String,
        #[serde(default)]
        params: Map<String, Value>,
        /// A light set for a moment, then put back (see `pulse`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        for_ms: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        then: Option<crate::pulse::Then>,
    },
    /// The same action on every device of a type, in a room or anywhere ("les volets du salon"):
    /// found when the timer runs, as a group of an automation (its command is empty).
    Devices {
        /// See `devices::TYPES`.
        device_type: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        room_id: Option<i64>,
        #[serde(rename = "trait")]
        trait_name: String,
        action: String,
        #[serde(default)]
        params: Map<String, Value>,
    },
    /// A scene (its command is empty).
    Scene {
        routine_id: i64,
    },
}

impl Target {
    /// Installation targeted (`None` for all installations).
    pub fn installation_id(&self) -> Option<i64> {
        match self {
            Target::Zone { installation_id, .. } | Target::Group { installation_id, .. } | Target::Installation { installation_id } => Some(*installation_id),
            Target::All | Target::Device { .. } | Target::Devices { .. } | Target::Scene { .. } => None,
        }
    }

    /// Zones targeted, in the current state of the installations.
    pub fn zones(&self, installations: &[InstallationView]) -> Vec<(i64, i64, i64)> {
        installations
            .iter()
            .flat_map(|i| i.zones.iter().map(move |z| (i, z)))
            .filter(|(i, z)| match self {
                Target::Zone { installation_id, system_id, zone_id } => i.id == *installation_id && z.system_id == *system_id && z.zone_id == *zone_id,
                Target::Group { installation_id, group } => i.id == *installation_id && z.group.as_deref() == Some(group.as_str()),
                Target::Installation { installation_id } => i.id == *installation_id,
                Target::All => true,
                Target::Device { .. } | Target::Devices { .. } | Target::Scene { .. } => false,
            })
            .filter(|(i, _)| i.controllable)
            .map(|(i, z)| (i.id, z.system_id, z.zone_id))
            .collect()
    }

    /// "Salon (Maison)", "groupe Étage (Maison)", "Maison", "toutes les installations".
    pub fn describe(&self, installations: &[InstallationView]) -> Text {
        let inst = |id: i64| installations.iter().find(|i| i.id == id);
        let inst_name = |id: i64| inst(id).map(|i| i.name.clone()).unwrap_or_else(|| format!("installation {id}"));
        match self {
            Target::Zone { installation_id, system_id, zone_id } => {
                let zone = inst(*installation_id)
                    .and_then(|i| i.zones.iter().find(|z| z.system_id == *system_id && z.zone_id == *zone_id))
                    .map(|z| z.name.clone())
                    .unwrap_or_else(|| format!("zone {zone_id}"));
                Text::plain(format!("{zone} ({})", inst_name(*installation_id)))
            }
            Target::Group { installation_id, group } => {
                let name = inst_name(*installation_id);
                crate::text!("groupe {0} ({1})", "group {0} ({1})", "grupo {0} ({1})", group, name)
            }
            Target::Installation { installation_id } => Text::plain(inst_name(*installation_id)),
            Target::All => crate::text!("toutes les installations", "all installations", "todas las instalaciones"),
            Target::Device { device_id, .. } => crate::text!("appareil {0}", "device {0}", "dispositivo {0}", device_id),
            Target::Devices { device_type, .. } => crate::text!("appareils {0}", "devices {0}", "dispositivos {0}", device_type),
            Target::Scene { routine_id } => crate::text!("scène {0}", "scene {0}", "escena {0}", routine_id),
        }
    }
}

/// The actions of a timer: one per zone; a mode change once per system.
pub fn actions(target: &Target, command: &ZoneCommand, installations: &[InstallationView]) -> Vec<Action> {
    let mut zones = target.zones(installations);
    zones.sort_unstable();
    zones.dedup();
    // The mode is system-wide: once per system is enough, but only when nothing else (setpoint,
    // sleep, speed…) has to reach every zone.
    if command.mode.is_some() && *command == (ZoneCommand { mode: command.mode, ..Default::default() }) {
        zones.dedup_by_key(|(i, s, _)| (*i, *s));
    }
    zones.into_iter().map(|(installation_id, system_id, zone_id)| Action { installation_id, system_id, zone_id, command: command.clone(), delay_minutes: None }).collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct TimerView {
    pub id: i64,
    pub label: Text,
    pub run_at: i64,
    pub target: Target,
    pub command: ZoneCommand,
    pub created_by: Option<String>,
    pub created_at: i64,
}

fn view(row: db::TimerRow) -> Option<TimerView> {
    Some(TimerView {
        id: row.id,
        label: Text::load(&row.label),
        run_at: row.run_at,
        target: serde_json::from_str(&row.target).ok()?,
        command: serde_json::from_str(&row.command).ok()?,
        created_by: row.created_by,
        created_at: row.created_at,
    })
}

pub async fn list(db: &Db) -> ApiResult<Vec<TimerView>> {
    Ok(db::list_timers(db).await?.into_iter().filter_map(view).collect())
}

#[derive(Debug, Deserialize)]
pub struct TimerInput {
    /// In how many minutes.
    pub delay_minutes: i64,
    pub target: Target,
    /// For a zone, a group, an installation or everything; empty for a device or a scene.
    #[serde(default)]
    pub command: ZoneCommand,
    #[serde(default)]
    pub label: Option<String>,
}

/// The step of an automation that does what a timer on a group of devices does.
pub fn group_step(target: &Target) -> Option<crate::automations::Step> {
    match target {
        Target::Devices { device_type, room_id, trait_name, action, params } => Some(crate::automations::Step::Group {
            device_type: device_type.clone(),
            room_id: *room_id,
            trait_name: trait_name.clone(),
            action: action.clone(),
            params: params.clone(),
        }),
        _ => None,
    }
}

/// Plans an action. Returns the timer.
pub async fn create(state: &AppState, input: &TimerInput, actor: &str) -> ApiResult<TimerView> {
    let (hub, db) = (&*state.hub, &state.db);
    if !(1..=MAX_DELAY_MINUTES).contains(&input.delay_minutes) {
        return Err(ApiError::bad_request("délai entre 1 minute et 7 jours"));
    }
    let (generated, command) = match &input.target {
        Target::Device { device_id, trait_name, action, params, for_ms, then } => {
            crate::pulse::check(trait_name, action, *for_ms, *then)?;
            let views = crate::devices::list(state).await?;
            let view = views.iter().find(|v| v.id == *device_id).ok_or_else(|| ApiError::bad_request("appareil introuvable"))?;
            crate::devices::check_action(view, &crate::devices::ActionInput { trait_name: trait_name.clone(), action: action.clone(), params: params.clone() })?;
            let context = crate::automations::Context::load(state).await?;
            (context.describe_device_action(*device_id, trait_name, action, params), ZoneCommand::default())
        }
        Target::Devices { device_type, room_id, trait_name, action, params } => {
            let context = crate::automations::Context::load(state).await?;
            let members = context.members(device_type, *room_id, trait_name);
            let first = members.first().ok_or_else(|| ApiError::bad_request("aucun appareil dans ce groupe"))?;
            crate::devices::check_action(first, &crate::devices::ActionInput { trait_name: trait_name.clone(), action: action.clone(), params: params.clone() })?;
            let what = group_step(&input.target).map(|step| context.describe_step(&step)).unwrap_or_default();
            (what, ZoneCommand::default())
        }
        Target::Scene { routine_id } => {
            let row = db::routine_by_id(db, *routine_id).await?.ok_or_else(|| ApiError::bad_request("scène introuvable"))?;
            (crate::text!("Lancer la scène « {0} »", "Start the scene “{0}”", "Lanzar la escena «{0}»", row.name), ZoneCommand::default())
        }
        _ => {
            if input.command.is_empty() {
                return Err(ApiError::bad_request("choisissez une action"));
            }
            let installations = hub.snapshot().await;
            if input.target.zones(&installations).is_empty() {
                return Err(ApiError::bad_request("aucune zone pilotable dans cette cible"));
            }
            let (verb, target) = (verb(&input.command), input.target.describe(&installations));
            (crate::text!("{0} · {1}", "{0} · {1}", "{0} · {1}", verb.arg(), target.arg()), input.command.clone())
        }
    };
    // Stored in every language (see `Text::store`), unless the user typed it.
    let label = match input.label.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
        Some(l) => Text::plain(l.chars().take(80).collect::<String>()),
        None => generated,
    };
    let run_at = db::now() + input.delay_minutes * 60;
    let row = db::insert_timer(db, &label.store(), run_at, &json!(input.target).to_string(), &json!(command).to_string(), actor).await?;
    let delay = human_delay(input.delay_minutes);
    hub.log(
        "routine",
        "info",
        input.target.installation_id(),
        Some(actor),
        crate::text!("Minuterie dans {0} : {1}", "Timer in {0}: {1}", "Temporizador en {0}: {1}", delay, label.arg()),
        None,
    )
    .await;
    hub.routines_changed();
    view(row).ok_or_else(|| ApiError::internal("timer not stored"))
}

pub async fn cancel(hub: &Hub, db: &Db, id: i64, actor: &str) -> ApiResult<()> {
    let row = db::timer_by_id(db, id).await?.ok_or_else(|| ApiError::not_found("minuterie introuvable"))?;
    db::delete_timer(db, id).await?;
    let label = Text::load(&row.label);
    let installation = serde_json::from_str::<Target>(&row.target).ok().and_then(|t| t.installation_id());
    hub.log("routine", "info", installation, Some(actor), crate::text!("Minuterie annulée : {0}", "Timer cancelled: {0}", "Temporizador cancelado: {0}", label.arg()), None).await;
    hub.routines_changed();
    Ok(())
}

/// "Éteindre", "Allumer 20°", "Consigne 19°", "Mode chaud".
pub fn verb(cmd: &ZoneCommand) -> Text {
    let mut parts: Vec<Text> = vec![];
    match cmd.on {
        Some(false) => return crate::text!("Éteindre", "Switch off", "Apagar"),
        Some(true) => parts.push(crate::text!("Allumer", "Switch on", "Encender")),
        None => {}
    }
    if let Some(m) = cmd.mode {
        let label = crate::hub::mode_label(m);
        parts.push(crate::text!("Mode {0}", "{0} mode", "Modo {0}", label.arg()));
    }
    if let Some(sp) = cmd.setpoint {
        parts.push(if parts.is_empty() { crate::text!("Consigne {0}°", "Setpoint {0}°", "Consigna {0}°", sp) } else { Text::plain(format!("{sp}°")) });
    }
    if parts.is_empty() {
        cmd.describe()
    } else {
        crate::hub::join(&parts, " ")
    }
}

pub fn human_delay(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}

/// Runs the timers whose time has come.
pub async fn run_due(state: &AppState) {
    let (hub, db) = (&*state.hub, &state.db);
    let due = match db::due_timers(db, db::now()).await {
        Ok(d) => d,
        Err(e) => {
            tracing::error!("timers: {e}");
            return;
        }
    };
    if due.is_empty() {
        return;
    }
    let installations = hub.snapshot().await;
    for row in due {
        // Delete first: a timer runs at most once, even if the server stops during the run.
        if let Err(e) = db::delete_timer(db, row.id).await {
            tracing::error!("timers: {e}");
            continue;
        }
        let actor = row.created_by.clone().unwrap_or_else(|| "Minuterie".into());
        let Some(t) = view(row) else { continue };
        let who = format!("{actor} · minuterie");
        let results = match &t.target {
            Target::Device { device_id, trait_name, action, params, for_ms, then } => {
                let input = crate::devices::ActionInput { trait_name: trait_name.clone(), action: action.clone(), params: params.clone() };
                let r = match for_ms {
                    Some(ms) => crate::pulse::act(state, *device_id, &input, *ms, then.unwrap_or_default(), &who).await,
                    None => crate::devices::act(state, *device_id, &input, &who).await,
                };
                vec![ActionResult { ok: r.is_ok(), error: r.err().map(|e| e.message) }]
            }
            Target::Devices { device_type, room_id, trait_name, action, params } => {
                let input = crate::devices::ActionInput { trait_name: trait_name.clone(), action: action.clone(), params: params.clone() };
                let members: Vec<i64> = match crate::automations::Context::load(state).await {
                    Ok(ctx) => ctx.members(device_type, *room_id, trait_name).iter().map(|d| d.id).collect(),
                    Err(_) => vec![],
                };
                if members.is_empty() {
                    vec![ActionResult { ok: false, error: Some(crate::text!("aucun appareil dans ce groupe", "no device in this group", "ningún dispositivo en este grupo")) }]
                } else {
                    let mut out = vec![];
                    for id in members {
                        let r = crate::devices::act_unless_kept(state, id, &input, &who).await;
                        out.push(ActionResult { ok: r.is_ok(), error: r.err().map(|e| e.message) });
                    }
                    out
                }
            }
            Target::Scene { routine_id } => {
                let r = match db::routine_by_id(db, *routine_id).await {
                    Ok(Some(row)) => crate::routines::run_routine(state, &row, &who).await,
                    Ok(None) => Err(ApiError::not_found(crate::text!("scène supprimée", "scene deleted", "escena eliminada"))),
                    Err(e) => Err(e.into()),
                };
                r.unwrap_or_else(|e| vec![ActionResult { ok: false, error: Some(e.message) }])
            }
            _ => run_actions(hub, &actions(&t.target, &t.command, &installations), &who).await,
        };
        let failed = results.iter().filter(|r| !r.ok).count();
        let (level, message) = if failed == 0 {
            ("info", crate::text!("Minuterie exécutée : {0}", "Timer run: {0}", "Temporizador ejecutado: {0}", t.label.arg()))
        } else {
            (
                "warn",
                crate::text!(
                    "Minuterie exécutée avec {0} échec(s) sur {1} : {2}",
                    "Timer run with {0} failure(s) out of {1}: {2}",
                    "Temporizador ejecutado con {0} fallo(s) de {1}: {2}",
                    failed,
                    results.len(),
                    t.label.arg()
                ),
            )
        };
        hub.log("routine", level, t.target.installation_id(), Some(&actor), message, Some(json!({ "results": results }))).await;
    }
    hub.routines_changed();
}

pub async fn run_loop(state: AppState) {
    let mut ticker = tokio::time::interval(Duration::from_secs(5));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        run_due(&state).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_delays() {
        assert_eq!(human_delay(30), "30 min");
        assert_eq!(human_delay(120), "2 h");
        assert_eq!(human_delay(95), "1 h 35");
    }
}
