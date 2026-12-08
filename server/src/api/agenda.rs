//! The day's timeline: what the automations, the timers and the schedules of the Airzone app do,
//! or did, from a day on.

use crate::access::Access;
use crate::auth::AuthUser;
use crate::automations::{agenda, Automation, Context};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::i18n::Text;
use crate::routines::{self, RoutineAction};
use crate::timers::Target;
use crate::AppState;
use axum::extract::{Query, State};
use axum::Json;
use chrono::{Datelike, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct AgendaQuery {
    /// "YYYY-MM-DD", local; today when not given.
    date: Option<String>,
    /// 1 to 7.
    days: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct AgendaItem {
    /// "automation" | "timer" | "airzone".
    pub source: &'static str,
    /// The id of the automation or timer (a number), or of the Airzone schedule (a string).
    pub id: Value,
    pub name: Text,
    pub at: i64,
    /// The end of what lasts: the sun on a façade, a long run, a schedule with an end.
    pub until: Option<i64>,
    /// It happened (a run of an automation, a past Airzone schedule).
    pub done: bool,
    /// "time" | "sun" | "facade" | "event" | "timer" | "airzone".
    pub trigger: &'static str,
    /// The types of the devices it drives (see `devices::TYPES`; the zones are "climate").
    pub types: Vec<&'static str>,
    /// The scene it starts, if any.
    pub scene: Option<String>,
    /// The devices it reads or drives (zones included), so that a page shows only the items of the
    /// installation chosen.
    pub devices: Vec<i64>,
    /// The installations whose zones it drives without naming a device (a scene, a timer, an
    /// Airzone schedule).
    pub installations: Vec<i64>,
}

#[derive(Serialize)]
pub struct Agenda {
    pub from: i64,
    pub to: i64,
    pub items: Vec<AgendaItem>,
}

/// What an item touches: its devices and the installations of its zones.
#[derive(Clone, Default)]
struct Touches {
    devices: Vec<i64>,
    installations: Vec<i64>,
}

impl Touches {
    fn device(&mut self, id: i64) {
        if !self.devices.contains(&id) {
            self.devices.push(id);
        }
    }

    fn installation(&mut self, id: i64) {
        if !self.installations.contains(&id) {
            self.installations.push(id);
        }
    }

    fn scene(&mut self, actions: &[RoutineAction]) {
        for a in actions {
            match a {
                RoutineAction::Zone(z) => self.installation(z.installation_id),
                RoutineAction::Device(d) => self.device(d.device_id),
            }
        }
    }
}

/// A rule the user sees: its row, itself, the types of the devices it drives, the scene it starts
/// and what it touches.
type Seen = (db::AutomationRow, Automation, Vec<&'static str>, Option<String>, Touches);

/// A run shorter than this is shown as a moment (seconds).
const LONG_RUN: i64 = 60;

fn device_type(ctx: &Context, id: i64) -> Option<&'static str> {
    let d = ctx.device(id)?;
    Some(if d.installation_id.is_some() { "climate" } else { crate::devices::type_of(&d.kind, &d.traits) })
}

fn push(types: &mut Vec<&'static str>, t: Option<&'static str>) {
    if let Some(t) = t.filter(|t| !types.contains(t)) {
        types.push(t);
    }
}

fn scene_types(ctx: &Context, actions: &[RoutineAction], types: &mut Vec<&'static str>) {
    for a in actions {
        match a {
            RoutineAction::Zone(_) => push(types, Some("climate")),
            RoutineAction::Device(d) => push(types, device_type(ctx, d.device_id)),
        }
    }
}

pub async fn day(State(state): State<AppState>, user: AuthUser, Query(q): Query<AgendaQuery>) -> ApiResult<Json<Agenda>> {
    let access = Access::of(&state.db, &user).await?;
    let ctx = Context::load(&state).await?;
    let first = match q.date.as_deref() {
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| ApiError::bad_request("date: YYYY-MM-DD"))?,
        None => chrono::DateTime::from_timestamp(ctx.now, 0).unwrap_or_default().with_timezone(&ctx.tz).date_naive(),
    };
    let count = q.days.unwrap_or(1).clamp(1, 7);
    let days: Vec<NaiveDate> = (0..count).map(|i| first + chrono::Days::new(i as u64)).collect();
    let bounds = |d: &NaiveDate| agenda::bounds(*d, &ctx).ok_or_else(|| ApiError::bad_request("date"));
    let (from, _) = bounds(&days[0])?;
    let (_, to) = bounds(days.last().unwrap_or(&first))?;

    let scenes: HashMap<i64, (String, Vec<RoutineAction>)> = db::list_routines(&state.db)
        .await?
        .iter()
        .map(|r| {
            let v = routines::to_view(r);
            (v.id, (v.name, v.actions))
        })
        .collect();
    let mut items = vec![];

    // Automations: what they will do, and what they did.
    let mut rules: HashMap<i64, Seen> = HashMap::new();
    for row in db::list_automations(&state.db).await? {
        let Some(rule) = Automation::of(&row) else { continue };
        if !super::automations::sees(&state, &access, &rule, &ctx).await? {
            continue;
        }
        let mut types = vec![];
        for id in rule.expanded_devices(&ctx) {
            push(&mut types, device_type(&ctx, id));
        }
        let mut touches = Touches::default();
        for id in rule.read_devices().into_iter().chain(rule.expanded_devices(&ctx)) {
            touches.device(id);
        }
        let scene = rule.scenes().first().and_then(|id| scenes.get(id)).map(|(n, _)| n.clone());
        for id in rule.scenes() {
            if let Some((_, actions)) = scenes.get(&id) {
                scene_types(&ctx, actions, &mut types);
                touches.scene(actions);
            }
        }
        rules.insert(row.id, (row, rule, types, scene, touches));
    }
    for (row, rule, types, scene, touches) in rules.values().filter(|(row, ..)| row.enabled) {
        let here = ctx.at(rule.place(&ctx));
        for day in &days {
            for slot in agenda::slots(rule, *day, &here)
                .into_iter()
                // What lasts and is not over yet is still shown.
                .filter(|s| s.until.unwrap_or(s.at) > ctx.now)
            {
                items.push(AgendaItem {
                    source: "automation",
                    id: json!(row.id),
                    name: Text::plain(row.name.clone()),
                    at: slot.at,
                    until: slot.until,
                    done: false,
                    trigger: slot.trigger,
                    types: types.clone(),
                    scene: scene.clone(),
                    devices: touches.devices.clone(),
                    installations: touches.installations.clone(),
                });
            }
        }
    }
    for run in db::automation_runs_between(&state.db, from, to).await? {
        let Some((row, rule, types, scene, touches)) = rules.get(&run.automation_id) else { continue };
        items.push(AgendaItem {
            source: "automation",
            id: json!(row.id),
            name: Text::plain(row.name.clone()),
            at: run.started_at,
            until: run.finished_at.filter(|f| f - run.started_at >= LONG_RUN),
            done: true,
            trigger: rule.triggers.first().map(agenda::kind).unwrap_or("event"),
            types: types.clone(),
            scene: scene.clone(),
            devices: touches.devices.clone(),
            installations: touches.installations.clone(),
        });
    }

    // Timers waiting.
    for t in super::timers::visible(&state, &access).await?.into_iter().filter(|t| (from..=to).contains(&t.run_at)) {
        let mut types = vec![];
        let mut scene = None;
        let mut touches = Touches::default();
        match &t.target {
            Target::Device { device_id, .. } => {
                push(&mut types, device_type(&ctx, *device_id));
                touches.device(*device_id);
            }
            Target::Devices { device_type, room_id, trait_name, .. } => {
                push(&mut types, crate::devices::TYPES.iter().copied().find(|t| t == device_type));
                for d in ctx.members(device_type, *room_id, trait_name) {
                    touches.device(d.id);
                }
            }
            Target::Scene { routine_id } => {
                if let Some((name, actions)) = scenes.get(routine_id) {
                    scene_types(&ctx, actions, &mut types);
                    touches.scene(actions);
                    scene = Some(name.clone());
                }
            }
            Target::Zone { installation_id, .. } | Target::Group { installation_id, .. } | Target::Installation { installation_id } => {
                push(&mut types, Some("climate"));
                touches.installation(*installation_id);
            }
            Target::All => push(&mut types, Some("climate")),
        }
        items.push(AgendaItem {
            source: "timer",
            id: json!(t.id),
            name: t.label,
            at: t.run_at,
            until: None,
            done: false,
            trigger: "timer",
            types,
            scene,
            devices: touches.devices,
            installations: touches.installations,
        });
    }

    // Schedules of the Airzone app.
    let schedules = super::schedules::visible(crate::airzone_schedules::list(&state).await?, &access).schedules;
    for s in schedules.into_iter().filter(|s| s.enabled) {
        let Some(time) = s.time.as_deref().and_then(time_of) else { continue };
        for day in days.iter().filter(|d| s.days.contains(&(d.weekday().number_from_monday() as u8))) {
            let Some(at) = local(*day, time, &ctx) else { continue };
            let until = s.end.as_ref().and_then(|e| time_of(&e.time)).and_then(|end| {
                let same = local(*day, end, &ctx)?;
                if same > at {
                    Some(same)
                } else {
                    local(day.succ_opt()?, end, &ctx)
                }
            });
            items.push(AgendaItem {
                source: "airzone",
                id: json!(s.id),
                name: Text::plain(s.name.clone()),
                at,
                until,
                done: at <= ctx.now,
                trigger: "airzone",
                types: vec!["climate"],
                scene: None,
                devices: vec![],
                installations: s.installation_id.into_iter().collect(),
            });
        }
    }

    items.sort_by_key(|i| i.at);
    Ok(Json(Agenda { from, to, items }))
}

fn time_of(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

fn local(day: NaiveDate, time: NaiveTime, ctx: &Context) -> Option<i64> {
    Some(day.and_time(time).and_local_timezone(ctx.tz).earliest()?.timestamp())
}
