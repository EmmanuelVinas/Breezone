//! The runs: the steps of a rule in the background, their history, the loop of the engine.

use super::*;

pub(super) fn text_json(t: &Text) -> Value {
    json!({ "fr": t.fr, "en": t.en, "es": t.es })
}

pub(super) fn text_of(v: &Value) -> Text {
    Text::load(&v.to_string())
}

/// A step done, as the history keeps it.
#[derive(Debug, Clone, Serialize)]
pub struct StepDone {
    pub what: Text,
    pub ok: bool,
    pub error: Option<Text>,
}

impl StepDone {
    pub(super) fn stored(&self) -> Value {
        json!({ "what": text_json(&self.what), "ok": self.ok, "error": self.error.as_ref().map(text_json) })
    }

    pub(super) fn load(v: &Value) -> StepDone {
        StepDone { what: text_of(&v["what"]), ok: v["ok"].as_bool().unwrap_or(false), error: v.get("error").filter(|e| !e.is_null()).map(text_of) }
    }
}

/// A run in the history.
#[derive(Debug, Clone, Serialize)]
pub struct RunView {
    pub started_at: i64,
    pub finished_at: Option<i64>,
    /// "then" | "else" | "skipped" | "busy"
    pub branch: String,
    pub reason: Text,
    /// "done" | "stopped" | "cancelled" | "interrupted"; `None` while it runs.
    pub ended: Option<String>,
    pub steps: Vec<StepDone>,
}

impl RunView {
    pub fn of(r: db::AutomationRun) -> RunView {
        let steps: Vec<Value> = serde_json::from_str(&r.steps).unwrap_or_default();
        RunView {
            started_at: r.started_at,
            finished_at: r.finished_at,
            branch: r.branch,
            reason: Text::load(&r.reason),
            ended: r.ended,
            steps: steps.iter().map(StepDone::load).collect(),
        }
    }
}

/// What a run under way holds: the priority and name of its rule, the devices it drove.
type Held = (i64, String, std::collections::HashSet<i64>);

/// The runs under way, by rule.
#[derive(Default)]
pub struct Runs {
    running: Mutex<HashMap<i64, (u64, tokio::task::AbortHandle, i64)>>,
    next: AtomicU64,
    /// The devices each run under way drove, by rule (with its priority and name): while it runs,
    /// an automation of a lower priority leaves them to it.
    holding: Mutex<HashMap<i64, Held>>,
}

impl Runs {
    fn hold(&self, row: &AutomationRow, device_id: i64) {
        let mut holding = self.holding.lock().unwrap_or_else(|e| e.into_inner());
        holding.entry(row.id).or_insert_with(|| (row.priority, row.name.clone(), std::collections::HashSet::new())).2.insert(device_id);
    }

    fn let_go(&self, rule: i64) {
        self.holding.lock().unwrap_or_else(|e| e.into_inner()).remove(&rule);
    }

    /// The run of a higher priority than `priority` (another rule) that holds a device: its name.
    pub fn holder(&self, device_id: i64, priority: i64, rule: i64) -> Option<(i64, String)> {
        let holding = self.holding.lock().unwrap_or_else(|e| e.into_inner());
        holding.iter().filter(|(id, (p, _, devices))| **id != rule && *p < priority && devices.contains(&device_id)).map(|(_, (p, n, _))| (*p, n.clone())).min()
    }

    pub fn is_running(&self, id: i64) -> bool {
        self.running.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&id)
    }

    /// Ends the run of a rule (changed, switched off, deleted); its history says it was cancelled.
    pub async fn cancel(&self, db: &db::Db, id: i64) {
        let taken = self.running.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        self.let_go(id);
        if let Some((_, handle, run_id)) = taken {
            handle.abort();
            if let Err(e) = db::finish_automation_run_ended(db, run_id, "cancelled").await {
                tracing::error!("automation {id}: {e}");
            }
        }
    }
}

/// Starts the actions of a branch in the background. `None` when the rule already runs and is set
/// to ignore a new start (the history tells it).
pub async fn start(state: &AppState, row: &AutomationRow, rule: &Automation, due: Due, ctx: Context, actor: &str) -> Option<tokio::task::JoinHandle<Vec<StepDone>>> {
    let Due { branch, reason, lasting, .. } = due;
    let runs = state.automations.clone();
    if runs.is_running(row.id) {
        match rule.mode {
            RunMode::Single => {
                let busy = crate::text!("{0} — déjà en cours", "{0} — already running", "{0} — ya en curso", reason.arg());
                if let Err(e) = db::insert_automation_run(&state.db, row.id, "busy", &busy.store(), true).await {
                    tracing::error!("automation {}: {e}", row.id);
                }
                let text = crate::text!(
                    "Automatisme « {0} » déjà en cours : {1} ignoré",
                    "Automation “{0}” already running: {1} ignored",
                    "Automatismo «{0}» ya en curso: {1} ignorado",
                    row.name,
                    reason.arg()
                );
                state.hub.log("automation", "info", None, Some(actor), text, Some(json!({ "automation_id": row.id }))).await;
                return None;
            }
            RunMode::Restart => {
                let old = runs.running.lock().unwrap_or_else(|e| e.into_inner()).remove(&row.id);
                if let Some((_, handle, run_id)) = old {
                    handle.abort();
                    if let Err(e) = db::finish_automation_run_ended(&state.db, run_id, "cancelled").await {
                        tracing::error!("automation {}: {e}", row.id);
                    }
                }
            }
        }
    }
    let run_id = match db::insert_automation_run(&state.db, row.id, branch.as_str(), &reason.store(), false).await {
        Ok(id) => id,
        Err(e) => {
            tracing::error!("automation {}: {e}", row.id);
            return None;
        }
    };
    if let Err(e) = db::set_automation_run(&state.db, row.id, db::now(), &reason.store()).await {
        tracing::error!("automation {}: {e}", row.id);
    }
    let started = crate::text!("Automatisme « {0} » démarré : {1}", "Automation “{0}” started: {1}", "Automatismo «{0}» iniciado: {1}", row.name, why(branch, &reason).arg());
    state.hub.log("automation", "info", None, Some(actor), started, Some(json!({ "automation_id": row.id, "run_id": run_id }))).await;
    let place = rule.place(&ctx);
    let steps = if branch == Branch::Else { rule.otherwise.clone() } else { rule.actions.clone() };
    // Only a lasting trigger that started the "then" steps tells when it is over.
    let until = lasting.filter(|_| branch == Branch::Then && !rule.over.is_empty()).and_then(|i| rule.triggers.get(i).cloned());
    let over = rule.over.clone();
    let generation = runs.next.fetch_add(1, Ordering::Relaxed);
    let (state2, row2, actor2) = (state.clone(), row.clone(), actor.to_string());
    // Registered before it starts, so that a run that ends at once removes itself.
    let mut running = runs.running.lock().unwrap_or_else(|e| e.into_inner());
    let task = tokio::spawn(async move {
        let mut p = Progress { run_id, place, out: vec![], touched: vec![], ending: false };
        let here = ctx.at(place);
        let ended = match until {
            None => execute(&state2, &row2, &steps, here, &actor2, &mut p).await,
            Some(trigger) => {
                let gone = ended_holding(&state2, &trigger, place);
                tokio::pin!(gone);
                let first = tokio::select! {
                    e = execute(&state2, &row2, &steps, here.clone(), &actor2, &mut p) => Some(e),
                    () = &mut gone => None,
                };
                match first {
                    Some("stopped") => "stopped",
                    finished => {
                        if finished.is_some() {
                            gone.await;
                        }
                        let what = here.describe_trigger(&trigger);
                        let what = if finished.is_some() {
                            crate::text!("ce n'est plus vrai : {0}", "no longer true: {0}", "ya no es cierto: {0}", what.arg())
                        } else {
                            crate::text!(
                                "ce n'est plus vrai : {0} — la suite est arrêtée",
                                "no longer true: {0} — the rest is stopped",
                                "ya no es cierto: {0} — el resto se detiene",
                                what.arg()
                            )
                        };
                        p.out.push(StepDone { what, ok: true, error: None });
                        let now = Context::load(&state2).await.map(|c| c.at(place)).unwrap_or(here);
                        p.ending = true;
                        execute(&state2, &row2, &over, now, &actor2, &mut p).await
                    }
                }
            }
        };
        let done = p.out;
        let stored = Value::Array(done.iter().map(StepDone::stored).collect()).to_string();
        if let Err(e) = db::finish_automation_run(&state2.db, run_id, ended, &stored).await {
            tracing::error!("automation {}: {e}", row2.id);
        }
        {
            let mut running = state2.automations.running.lock().unwrap_or_else(|e| e.into_inner());
            if running.get(&row2.id).is_some_and(|(g, _, _)| *g == generation) {
                running.remove(&row2.id);
                state2.automations.let_go(row2.id);
            }
        }
        log_run(&state2, &row2, branch, &reason, &done, ended, &actor2).await;
        state2.hub.routines_changed();
        done
    });
    running.insert(row.id, (generation, task.abort_handle(), run_id));
    drop(running);
    state.hub.routines_changed();
    Some(task)
}

/// Why a run started, with its branch.
fn why(branch: Branch, reason: &Text) -> Text {
    match branch {
        Branch::Else => crate::text!("{0} (sinon)", "{0} (else)", "{0} (si no)", reason.arg()),
        _ => reason.clone(),
    }
}

/// What a run did, step by step (a failed step with its error), in a few words.
fn steps_text(done: &[StepDone]) -> Text {
    const SHOWN: usize = 4;
    Text::build(|lang| {
        let mut parts: Vec<String> = done
            .iter()
            .take(SHOWN)
            .map(|s| match &s.error {
                Some(e) if !s.ok => format!("{} ✗ {}", s.what.get(lang), e.get(lang)),
                _ => s.what.get(lang).to_string(),
            })
            .collect();
        if done.len() > SHOWN {
            parts.push("…".into());
        }
        parts.join(" ; ")
    })
}

/// The end of a run in the activity feed: why it started, how it ended, and what each step did
/// (an error said in full, to find a problem from the feed).
pub(super) async fn log_run(state: &AppState, row: &AutomationRow, branch: Branch, reason: &Text, done: &[StepDone], ended: &str, actor: &str) {
    let failed = done.iter().filter(|s| !s.ok).count();
    let what = why(branch, reason);
    let steps = steps_text(done);
    let (level, message) = if failed == 0 && ended == "done" {
        (
            "info",
            crate::text!(
                "Automatisme « {0} » terminé : {1} — {2}",
                "Automation “{0}” done: {1} — {2}",
                "Automatismo «{0}» terminado: {1} — {2}",
                row.name,
                what.arg(),
                steps.arg()
            ),
        )
    } else if failed == 0 {
        (
            "info",
            crate::text!(
                "Automatisme « {0} » arrêté après une attente : {1} — {2}",
                "Automation “{0}” stopped after a wait: {1} — {2}",
                "Automatismo «{0}» detenido tras una espera: {1} — {2}",
                row.name,
                what.arg(),
                steps.arg()
            ),
        )
    } else {
        (
            "warn",
            crate::text!(
                "Automatisme « {0} » : {1} échec(s) sur {2} — {3} — {4}",
                "Automation “{0}”: {1} failure(s) out of {2} — {3} — {4}",
                "Automatismo «{0}»: {1} fallo(s) de {2} — {3} — {4}",
                row.name,
                failed,
                done.len(),
                what.arg(),
                steps.arg()
            ),
        )
    };
    let data = json!({ "automation_id": row.id, "results": done });
    state.hub.log("automation", level, None, Some(actor), message, Some(data)).await;
}

/// A device a run drove, and its state before.
pub(super) struct Touched {
    pub(super) device_id: i64,
    pub(super) trait_name: String,
    /// The last action on it, and every setting the run changed.
    pub(super) action: String,
    pub(super) keys: Vec<String>,
    pub(super) before: Map<String, Value>,
    /// The last value the run gave to each setting.
    pub(super) set: Map<String, Value>,
    /// The number of the last action the run sent it (`Hub::note_action`): another one since, from
    /// anyone, and it is not put back.
    pub(super) acted: Option<u64>,
}

/// Settings someone changed since the run set them: neither what the run gave nor what was there
/// before (a device that has not caught up yet, or that was put back by hand, still counts as ours).
pub(super) fn changed_since(t: &Touched, now: &Map<String, Value>) -> Vec<String> {
    let same = |a: &Value, b: &Value| match (a.as_f64(), b.as_f64()) {
        // A setpoint comes back rounded to the device's step (0.5 °C on Airzone).
        (Some(x), Some(y)) => (x - y).abs() < 0.3,
        _ => a == b,
    };
    t.set
        .iter()
        .filter(|(k, v)| match now.get(*k).filter(|n| !n.is_null()) {
            Some(n) => !same(n, v) && t.before.get(*k).is_none_or(|b| !same(n, b)),
            None => false,
        })
        .map(|(k, _)| k.clone())
        .collect()
}

/// The action that puts back `before` after `action` set `keys` (`None`: nothing to put back).
pub(super) fn undo(trait_name: &str, action: &str, keys: &[String], before: &Map<String, Value>) -> Option<(String, Map<String, Value>)> {
    let get = |k: &str| before.get(k).filter(|v| !v.is_null());
    match (trait_name, action) {
        ("ev.charger", "start" | "stop") => Some((if get("status").and_then(Value::as_str) == Some("charging") { "start" } else { "stop" }.into(), Map::new())),
        ("ev.charger", "set_auto_limit") => Some(("set_auto_limit".into(), Map::from_iter([("on".into(), get("auto_limit")?.clone())]))),
        (_, "boost") => (get("boost").and_then(Value::as_bool) == Some(false)).then(|| ("stop_boost".into(), Map::new())),
        (_, "stop" | "stop_boost") => None,
        _ => {
            let params: Map<String, Value> = keys.iter().filter_map(|k| Some((k.clone(), get(k)?.clone()))).collect();
            (!params.is_empty()).then(|| (action.to_string(), params))
        }
    }
}

pub(super) async fn apply(state: &AppState, ctx: &Context, device_id: i64, input: &ActionInput, actor: &str) -> ApiResult<()> {
    let view = ctx.device(device_id).ok_or_else(|| ApiError::not_found("device not found"))?;
    if devices::spared(view, input) {
        return Ok(());
    }
    devices::check_action(view, input)?;
    devices::apply(state, view, input, actor).await
}

/// Drives a device, remembering what it was before so that "put back" can undo it.
#[allow(clippy::too_many_arguments)]
async fn drive(state: &AppState, ctx: &Context, p: &mut Progress, device_id: i64, trait_name: &str, action: &str, params: &Map<String, Value>, who: &str) -> ApiResult<()> {
    let keys: Vec<String> = params.keys().cloned().collect();
    match p.touched.iter_mut().find(|t| t.device_id == device_id && t.trait_name == trait_name) {
        Some(t) => {
            t.action = action.to_string();
            t.set.extend(params.clone());
            for k in keys {
                if !t.keys.contains(&k) {
                    t.keys.push(k);
                }
            }
        }
        None => p.touched.push(Touched {
            device_id,
            trait_name: trait_name.to_string(),
            action: action.to_string(),
            keys,
            before: ctx.device(device_id).and_then(|d| d.state.as_object().cloned()).unwrap_or_default(),
            set: params.clone(),
            acted: None,
        }),
    }
    let input = ActionInput { trait_name: trait_name.to_string(), action: action.to_string(), params: params.clone() };
    apply(state, ctx, device_id, &input, who).await?;
    let acted = ctx.device(device_id).and_then(|d| state.hub.last_action(&devices::action_key(d)));
    if let Some(t) = p.touched.iter_mut().find(|t| t.device_id == device_id && t.trait_name == trait_name) {
        t.acted = acted;
    }
    Ok(())
}

/// When a time of day ("06:00") next comes after `now`.
fn next_clock(now: i64, at: chrono::NaiveTime, tz: chrono_tz::Tz) -> Option<i64> {
    use chrono::TimeZone;
    let day = crate::rollup::local_day(now, tz);
    (0..2).filter_map(|d| tz.from_local_datetime(&(day + chrono::Days::new(d)).and_time(at)).earliest()).map(|t| t.timestamp()).find(|t| *t > now)
}

pub(super) fn done(what: Text, r: ApiResult<()>) -> StepDone {
    StepDone { what, ok: r.is_ok(), error: r.err().map(|e| e.message) }
}

/// Returns once `trigger` no longer holds: past its threshold back by the margin (a measure), or
/// changed (a state, the sun on a façade, presence), for as long as it had to hold to start.
pub(super) async fn ended_holding(state: &AppState, trigger: &Trigger, place: Option<i64>) {
    let mut since: Option<i64> = None;
    loop {
        tokio::time::sleep(POLL).await;
        let Ok(ctx) = Context::load(state).await else { continue };
        let ctx = ctx.at(place);
        // What cannot be read is not an end.
        let Some(Look::Holds { released: true, for_minutes, .. }) = trigger.look(&ctx, ctx.now) else {
            since = None;
            continue;
        };
        if ctx.now - *since.get_or_insert(ctx.now) >= for_minutes * 60 {
            return;
        }
    }
}

/// What a run did so far: kept outside the steps, so that a run cut short (its lasting trigger is
/// over) still tells what it did and puts back what it drove.
pub(super) struct Progress {
    run_id: i64,
    /// The installation the rule is about (its sun, its weather).
    place: Option<i64>,
    out: Vec<StepDone>,
    touched: Vec<Touched>,
    /// The steps of when it is no longer true: what someone else changed since the run is left.
    ending: bool,
}

impl Progress {
    /// Another action reached a device since the run last drove it (by hand, another automation, a
    /// routine, the surplus…): the run has lost it, as if it had locked it and the lock was taken.
    fn lost(&self, state: &AppState, ctx: &Context, device_id: i64) -> bool {
        let Some(acted) = self.touched.iter().filter(|t| t.device_id == device_id).filter_map(|t| t.acted).max() else { return false };
        ctx.device(device_id).and_then(|d| state.hub.last_action(&devices::action_key(d))) != Some(acted)
    }
}

/// A device left as it is at the end of a run: someone changed it in the meantime.
fn left_as_it_is(ctx: &Context, device_id: i64) -> StepDone {
    let name = ctx.device_name(device_id);
    let what = crate::text!(
        "{0} laissé tel quel : une autre action l'a changé entre-temps",
        "{0} left as it is: another action changed it in the meantime",
        "{0} se deja como está: otra acción lo cambió mientras tanto",
        name.arg()
    );
    StepDone { what, ok: true, error: None }
}

/// Why a device is left to another automation, of a higher priority, which holds it now: a run of
/// it under way drove the device, or it put the device on the solar surplus (a charger: told to
/// charge on the surplus). `None`: this one may drive it.
pub(super) async fn yields_to(state: &AppState, row: &AutomationRow, device_id: i64) -> Option<String> {
    if let Some((_, name)) = state.automations.holder(device_id, row.priority, row.id) {
        return Some(name);
    }
    let rules = db::list_automations(&state.db).await.ok()?;
    let higher = |owner: Option<i64>| {
        let owner = owner.filter(|o| *o != row.id)?;
        rules.iter().find(|r| r.id == owner && r.enabled && r.priority < row.priority).map(|r| r.name.clone())
    };
    let on_surplus = db::list_surplus_loads(&state.db).await.ok()?.into_iter().find(|l| l.device_id == device_id && l.enabled);
    if let Some(name) = on_surplus.and_then(|l| higher(l.automation_id)) {
        return Some(name);
    }
    let plan = db::charger_plan(&state.db, device_id).await.ok()??;
    if crate::charging::Mode::of_row(&plan) == crate::charging::Mode::Solar {
        return higher(plan.automation_id);
    }
    None
}

/// A step left to an automation of a higher priority, in words.
fn yielded(ctx: &Context, device_id: i64, to: &str) -> StepDone {
    let name = ctx.device_name(device_id);
    let what =
        crate::text!("{0} laissé à « {1} », de priorité plus haute", "{0} left to “{1}”, of a higher priority", "{0} se deja a «{1}», de prioridad más alta", name.arg(), to);
    StepDone { what, ok: true, error: None }
}

/// Runs the steps one after the other. Returns how it ended.
pub(super) async fn execute(state: &AppState, row: &AutomationRow, steps: &[Step], mut ctx: Context, actor: &str, p: &mut Progress) -> &'static str {
    let (run_id, place) = (p.run_id, p.place);
    let who = format!("{actor} · automatisme « {} »", row.name);
    let reload = |ctx: Context| async move { Context::load(state).await.map(|c| c.at(place)).unwrap_or(ctx) };
    for step in steps {
        let what = ctx.describe_step(step);
        match step {
            Step::Device { device_id, trait_name, action, params } => {
                if p.ending && p.lost(state, &ctx, *device_id) {
                    p.out.push(left_as_it_is(&ctx, *device_id));
                    continue;
                }
                if let Some(to) = yields_to(state, row, *device_id).await {
                    p.out.push(yielded(&ctx, *device_id, &to));
                    continue;
                }
                state.automations.hold(row, *device_id);
                let r = drive(state, &ctx, p, *device_id, trait_name, action, params, &who).await;
                p.out.push(done(what, r));
            }
            Step::Group { device_type, room_id, trait_name, action, params } => {
                let members: Vec<i64> = ctx.members(device_type, *room_id, trait_name).iter().map(|d| d.id).collect();
                let mut r = if members.is_empty() {
                    Err(ApiError::not_found(crate::text!("aucun appareil dans ce groupe", "no device in this group", "ningún dispositivo en este grupo")))
                } else {
                    Ok(())
                };
                // Every device is driven, even after one fails; the first failure is told.
                for id in members {
                    if p.ending && p.lost(state, &ctx, id) {
                        p.out.push(left_as_it_is(&ctx, id));
                        continue;
                    }
                    if let Some(to) = yields_to(state, row, id).await {
                        p.out.push(yielded(&ctx, id, &to));
                        continue;
                    }
                    state.automations.hold(row, id);
                    let one = drive(state, &ctx, p, id, trait_name, action, params, &who).await;
                    if r.is_ok() {
                        r = one;
                    }
                }
                p.out.push(done(what, r));
            }
            Step::Scene { routine_id } => {
                let r = async {
                    let row = db::routine_by_id(&state.db, *routine_id).await?.ok_or_else(|| ApiError::not_found("routine not found"))?;
                    let results = crate::routines::run_routine(state, &row, &who).await?;
                    match results.iter().filter(|r| !r.ok).count() {
                        0 => Ok(()),
                        failed => Err(ApiError::bad_gateway(crate::text!("{0} action(s) en échec", "{0} action(s) failed", "{0} acción(es) con fallo", failed))),
                    }
                }
                .await;
                p.out.push(done(what, r));
            }
            Step::Wait { seconds } => {
                tokio::time::sleep(Duration::from_secs(*seconds as u64)).await;
                ctx = reload(ctx).await;
                p.out.push(done(what, Ok(())));
            }
            Step::WaitUntil { condition, for_seconds, timeout_seconds, on_timeout } => {
                let started = tokio::time::Instant::now();
                let deadline = started + Duration::from_secs(*timeout_seconds as u64);
                let mut since: Option<tokio::time::Instant> = None;
                let reached = loop {
                    ctx = reload(ctx).await;
                    let now = tokio::time::Instant::now();
                    if condition.met(&ctx) == Some(true) {
                        let held = *since.get_or_insert(now);
                        if now.duration_since(held).as_secs() as i64 >= *for_seconds {
                            break true;
                        }
                    } else {
                        since = None;
                    }
                    if now >= deadline {
                        break false;
                    }
                    tokio::time::sleep(POLL.min(deadline.saturating_duration_since(now)).max(Duration::from_millis(100))).await;
                };
                if reached {
                    p.out.push(done(what, Ok(())));
                } else {
                    let late = crate::text!("{0} — temps écoulé", "{0} — time is up", "{0} — tiempo agotado", what.arg());
                    p.out.push(StepDone { what: late, ok: true, error: None });
                    if *on_timeout == OnTimeout::Stop {
                        save_steps(state, run_id, &p.out).await;
                        return "stopped";
                    }
                }
            }
            Step::Notify { message } => {
                p.out.push(done(what, notify(state, &row.name, message.trim(), actor).await));
            }
            Step::ChargerProfile { device_id, profile_id, mode, solar } => {
                if let Some(to) = yields_to(state, row, *device_id).await {
                    p.out.push(yielded(&ctx, *device_id, &to));
                    continue;
                }
                state.automations.hold(row, *device_id);
                let mode = crate::charging::Mode::of_step(*mode, *profile_id);
                // Whatever its app was set to: Breezone switches it off as it drives the charger.
                let r = match ctx.device(*device_id) {
                    Some(_) => crate::charging::set(state, *device_id, crate::charging::Choice { mode, profile_id: *profile_id, solar: *solar }, Some(row.id)).await,
                    None => Err(ApiError::not_found("device not found")),
                };
                p.out.push(done(what, r));
            }
            Step::Surplus { device_id, enabled: true, power: Some(power), min_on_minutes, tolerance, mode, setpoint } => {
                if let Some(to) = yields_to(state, row, *device_id).await {
                    p.out.push(yielded(&ctx, *device_id, &to));
                    continue;
                }
                state.automations.hold(row, *device_id);
                use crate::surplus::ClimateMode;
                let r = async {
                    let rows = db::list_surplus_loads(&state.db).await?;
                    let position = rows.iter().find(|r| r.device_id == *device_id).map(|r| r.position).unwrap_or_else(|| rows.iter().map(|r| r.position + 1).max().unwrap_or(0));
                    let row = db::SurplusLoadRow {
                        position,
                        power: Some(*power),
                        min_on_minutes: *min_on_minutes,
                        tolerance: *tolerance,
                        heat_setpoint: setpoint.filter(|_| *mode == Some(ClimateMode::Heat)),
                        cool_setpoint: setpoint.filter(|_| *mode == Some(ClimateMode::Cool)),
                        automation_id: Some(row.id),
                        ..db::SurplusLoadRow::charger(*device_id)
                    };
                    db::upsert_surplus_load(&state.db, &row).await?;
                    state.surplus.release(*device_id).await;
                    Ok(())
                }
                .await;
                p.out.push(done(what, r));
            }
            Step::Surplus { device_id, enabled, .. } => {
                if let Some(to) = yields_to(state, row, *device_id).await {
                    p.out.push(yielded(&ctx, *device_id, &to));
                    continue;
                }
                state.automations.hold(row, *device_id);
                let r = async {
                    if !db::set_surplus_load_enabled(&state.db, *device_id, *enabled).await? {
                        return Err(ApiError::not_found(crate::text!(
                            "cet appareil n'est plus dans la liste du surplus solaire",
                            "this device is no longer in the list of the solar surplus",
                            "este dispositivo ya no está en la lista del excedente solar"
                        )));
                    }
                    // Given back to the surplus: it steers it again at once.
                    if *enabled {
                        state.surplus.release(*device_id).await;
                    }
                    Ok(())
                }
                .await;
                p.out.push(done(what, r));
            }
            Step::ChargerNow { device_id, kw, until, kwh } => {
                if let Some(to) = yields_to(state, row, *device_id).await {
                    p.out.push(yielded(&ctx, *device_id, &to));
                    continue;
                }
                state.automations.hold(row, *device_id);
                let r = match ctx.device(*device_id) {
                    Some(d) => {
                        let until = until.as_deref().and_then(crate::price::clock).and_then(|t| next_clock(ctx.now, t, ctx.tz));
                        crate::charging::charge_now(state, d, &crate::charging::NowInput { kw: *kw, until, kwh: *kwh }).await
                    }
                    None => Err(ApiError::not_found("device not found")),
                };
                p.out.push(done(what, r));
            }
            Step::Restore => {
                p.out.push(done(what, Ok(())));
                ctx = reload(ctx).await;
                for t in p.touched.drain(..).rev() {
                    let Some((action, params)) = undo(&t.trait_name, &t.action, &t.keys, &t.before) else { continue };
                    let name = ctx.device_name(t.device_id);
                    let now = ctx.device(t.device_id).and_then(|d| d.state.as_object().cloned()).unwrap_or_default();
                    // Another action since (by hand, another automation, a routine, the surplus…).
                    let last = ctx.device(t.device_id).and_then(|d| state.hub.last_action(&devices::action_key(d)));
                    if t.acted.is_some() && last != t.acted {
                        p.out.push(left_as_it_is(&ctx, t.device_id));
                        continue;
                    }
                    if !changed_since(&t, &now).is_empty() {
                        let what = crate::text!(
                            "{0} laissé tel quel : changé entre-temps",
                            "{0} left as it is: changed in the meantime",
                            "{0} se deja como está: cambiado mientras tanto",
                            name.arg()
                        );
                        p.out.push(StepDone { what, ok: true, error: None });
                        continue;
                    }
                    let how = ctx.describe_action(t.device_id, &t.trait_name, &action, &params);
                    let what = crate::text!("remettre {0} : {1}", "put back {0}: {1}", "dejar {0}: {1}", name.arg(), how.arg());
                    let input = ActionInput { trait_name: t.trait_name.clone(), action, params };
                    p.out.push(done(what, apply(state, &ctx, t.device_id, &input, &who).await));
                }
            }
        }
        save_steps(state, run_id, &p.out).await;
    }
    "done"
}

/// Tells a message: in the activity feed (the open apps show it at once) and, when set, to an
/// ntfy topic (a phone notification, with no account and no cloud of ours).
pub async fn notify(state: &AppState, rule: &str, message: &str, actor: &str) -> ApiResult<()> {
    let text = crate::text!("{0} : {1}", "{0}: {1}", "{0}: {1}", rule, message);
    state.hub.log("notification", "info", None, Some(actor), text, None).await;
    let Some(url) = db::get_setting(&state.db, NTFY).await?.filter(|u| !u.trim().is_empty()) else { return Ok(()) };
    let sent = reqwest::Client::new()
        .post(url.trim())
        // In the address: a header carries no accent.
        .query(&[("title", format!("Breezone · {rule}")), ("tags", "house".into())])
        .timeout(Duration::from_secs(10))
        .body(message.to_string())
        .send()
        .await
        .and_then(|r| r.error_for_status());
    sent.map(|_| ()).map_err(|e| {
        let e = e.without_url().to_string();
        ApiError::bad_gateway(crate::text!("ntfy : {0}", "ntfy: {0}", "ntfy: {0}", e))
    })
}

/// No rule starts by itself until this time (`Some(0)`: until switched back on). A failed read is
/// an error, not "not paused": a holiday pause must not be skipped because the database hiccuped.
pub async fn paused_until(db: &db::Db) -> sqlx::Result<Option<i64>> {
    let until = db::get_setting(db, PAUSED).await?.and_then(|v| v.parse::<i64>().ok());
    Ok(until.filter(|u| *u == 0 || *u > db::now()))
}

/// Keeps the steps done so far, so that the history shows a run that waits.
pub(super) async fn save_steps(state: &AppState, run_id: i64, done: &[StepDone]) {
    let stored = Value::Array(done.iter().map(StepDone::stored).collect()).to_string();
    if let Err(e) = db::set_automation_run_steps(&state.db, run_id, &stored).await {
        tracing::error!("automation run {run_id}: {e}");
    }
}

/// Looks at the rules once: starts those that are due.
pub async fn tick(state: &AppState, engine: &mut Engine) {
    let rows = match db::list_automations(&state.db).await {
        Ok(rows) => rows,
        Err(e) => return tracing::error!("automations: {e}"),
    };
    if !rows.iter().any(|r| r.enabled) {
        engine.watches.clear();
        engine.checked = db::now();
        return;
    }
    // On holiday: nothing starts by itself; what happened meanwhile is not caught up afterwards.
    match paused_until(&state.db).await {
        Ok(None) => {}
        Ok(Some(_)) => {
            engine.checked = db::now();
            return;
        }
        // Unknown: nothing starts this time.
        Err(e) => return tracing::error!("automations: {e}"),
    }
    let ctx = match Context::load(state).await {
        Ok(ctx) => ctx,
        Err(e) => return tracing::error!("automations: {}", e.message.en),
    };
    let rules: Vec<(AutomationRow, Automation)> = rows.into_iter().filter_map(|row| Automation::of(&row).map(|rule| (row, rule))).collect();
    for due in engine.due(&rules, &ctx) {
        let Some((row, rule)) = rules.iter().find(|(row, _)| row.id == due.id) else { continue };
        if due.branch == Branch::Skipped {
            if let Err(e) = db::insert_automation_run(&state.db, row.id, "skipped", &due.reason.store(), true).await {
                tracing::error!("automation {}: {e}", row.id);
            }
            state.hub.routines_changed();
            continue;
        }
        start(state, row, rule, due, ctx.clone(), ACTOR).await;
    }
}

pub async fn run_loop(state: AppState) {
    if let Err(e) = db::interrupt_automation_runs(&state.db).await {
        tracing::error!("automations: {e}");
    }
    let now = db::now();
    // A fixed time missed during a short stop still runs.
    let kept = db::get_setting(&state.db, CHECKED).await.ok().flatten().and_then(|v| v.parse::<i64>().ok());
    let mut engine = Engine::new(kept.unwrap_or(now).clamp(now - CATCH_UP, now));
    let mut saved = now;
    let mut ticker = tokio::time::interval(Duration::from_secs(5));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        tick(&state, &mut engine).await;
        if engine.checked - saved >= 60 {
            saved = engine.checked;
            if let Err(e) = db::set_setting(&state.db, CHECKED, &saved.to_string()).await {
                tracing::error!("automations: {e}");
            }
        }
    }
}
