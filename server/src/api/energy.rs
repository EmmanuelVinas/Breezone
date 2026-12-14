//! The energy of the home (energy page), and the history of each device.

use crate::access::Access;
use crate::accounts::linky::{self, Usage};
use crate::auth::AuthUser;
use crate::db;
use crate::devices::{self, DeviceView};
use crate::energy::{self, DayEnergy, Measure};
use crate::error::{ApiError, ApiResult};
use crate::rollup::midnight;
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::Json;
use chrono::{Days, NaiveDate};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// The energy of the home: for the users given its measures (type "energy" or "solar"), or all the
/// devices of the modules.
pub(crate) async fn reads_energy(state: &AppState, user: &AuthUser) -> ApiResult<()> {
    let access = Access::of(&state.db, user).await?;
    if access.sees_type("energy") || access.sees_type("solar") {
        Ok(())
    } else {
        Err(ApiError::forbidden("vous n'avez pas accès à l'énergie de la maison"))
    }
}

/// Every point of the history stands for this long at most (then the device was not read).
fn max_span(state: &AppState) -> i64 {
    state.cfg.history_interval_secs * 2
}

/// The energy measures of the home (see [`energy::measures`]).
async fn measures(state: &AppState, devices: &[DeviceView]) -> ApiResult<Vec<Measure>> {
    let rooms: HashMap<i64, String> = db::list_rooms(&state.db).await?.into_iter().map(|r| (r.id, r.name)).collect();
    Ok(energy::measures(devices, &rooms))
}

/// The home now, from the last reading of its measures (every few seconds).
pub async fn live(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<energy::LiveView>> {
    reads_energy(&state, &user).await?;
    let devices = devices::list(&state).await?;
    let mut view = energy::live_of(&state.db, &devices).await?;
    let usage = linky::usage(&state).await?;
    if usage != Usage::None {
        view.linky = Some(usage.as_str());
        // Linky as the grid: the page exists, without a live figure.
        view.roles.grid |= usage == Usage::Grid;
    }
    Ok(Json(view))
}

/// Fills the days the grid measure has nothing (before it was there, its outages, or none at all)
/// from Linky when it stands for the grid or backs it up, and gives Linky's own figure on each
/// day it knows (to compare the two, and to show it on demand).
async fn with_linky(state: &AppState, days: &mut [DayEnergy], measures: &[Measure], installation_id: Option<i64>) -> ApiResult<()> {
    if days.is_empty() || linky::usage(state).await? == Usage::None {
        return Ok(());
    }
    let tz = state.cfg.timezone;
    let first = days.iter().filter_map(|d| NaiveDate::parse_from_str(&d.day, "%Y-%m-%d").ok()).min().unwrap_or_else(|| today(tz));
    let back = (today(tz) - first).num_days().max(0) as u64 + 1;
    let view = linky::view(state, back, installation_id).await?;
    let by_day: HashMap<&str, &linky::LinkyDay> = view.days.iter().map(|d| (d.day.as_str(), d)).collect();
    let grid: Vec<i64> = measures.iter().filter(|m| m.role == energy::Role::Grid).map(|m| m.device_id).collect();
    let tariffs = crate::api::price::tariffs(state, installation_id).await?;
    let r3 = |v: f64| (v * 1000.0).round() / 1000.0;
    for d in days.iter_mut() {
        let Some(l) = by_day.get(d.day.as_str()) else { continue };
        let Some(drawn) = l.consumption else { continue };
        d.linky = Some(drawn);
        if d.devices.iter().any(|e| grid.contains(&e.device_id)) {
            continue;
        }
        let returned = l.production.unwrap_or(0.0);
        d.imported = Some(drawn);
        d.exported = l.production;
        let consumption = (drawn - returned + d.production.unwrap_or(0.0) + d.discharged.unwrap_or(0.0) - d.charged.unwrap_or(0.0)).max(0.0);
        d.consumption = Some(r3(consumption));
        d.self_consumed = d.production.map(|p| r3((p - returned).max(0.0)));
        let measured: f64 = d.consumers.iter().map(|c| c.energy).sum();
        d.other = Some(r3((consumption - measured).max(0.0)));
        // Linky's cost of the day (each half hour at its price when it knows them).
        if let (Some(cost), Ok(date)) = (l.cost, NaiveDate::parse_from_str(&d.day, "%Y-%m-%d")) {
            let subscription = crate::price::day_cost(&tariffs, &|_| None, tz, date, &[], 1800).map_or(0.0, |c| c.subscription);
            d.cost = Some(crate::price::DayCost { energy: (cost - subscription).max(0.0), subscription, ..Default::default() });
        }
        d.source = Some("linky".into());
    }
    Ok(())
}

fn today(tz: Tz) -> NaiveDate {
    chrono::Utc::now().with_timezone(&tz).date_naive()
}

/// The spans of the measures from `since` to `until`.
async fn spans(state: &AppState, measures: &[Measure], since: i64, until: i64) -> ApiResult<Vec<energy::Span>> {
    let ids: Vec<i64> = measures.iter().map(|m| m.device_id).collect();
    // From one point earlier: the first span of the period starts before it.
    let samples = db::device_samples(&state.db, &ids, energy::FIELDS, since - max_span(state), until).await?;
    Ok(energy::spans(&samples, max_span(state)))
}

#[derive(Deserialize)]
pub struct DayQuery {
    /// "YYYY-MM-DD", today by default.
    pub date: Option<String>,
    /// Whose prices the costs are at (the home by default).
    pub installation_id: Option<i64>,
}

/// Length of a point of the curve of a day.
const BUCKET: i64 = 900;

#[derive(Serialize)]
pub struct DayView {
    pub date: String,
    /// Seconds per point.
    pub bucket: i64,
    pub points: Vec<energy::CurvePoint>,
    pub totals: DayEnergy,
    /// "linky": no grid measure that day, the points are Linky's half hours.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<&'static str>,
    /// Linky's half hours of that day (mean power, W), when it backs up the grid: shown on demand.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub linky: Vec<LinkyPoint>,
    /// The consumption line by line, a value per point (none on a day from Linky).
    pub lines: energy::Lines,
}

#[derive(Serialize, Clone, Copy)]
pub struct LinkyPoint {
    pub ts: i64,
    pub power: f64,
}

/// Linky's half hours from `from` to `until`, when it stands for the grid or backs it up.
async fn linky_points(state: &AppState, from: i64, until: i64) -> ApiResult<Vec<LinkyPoint>> {
    if linky::usage(state).await? == Usage::None {
        return Ok(vec![]);
    }
    let Some(prm) = linky::prm(state).await? else { return Ok(vec![]) };
    Ok(db::linky_curve(&state.db, &prm, from, until).await?.into_iter().map(|(ts, power)| LinkyPoint { ts, power }).collect())
}

/// The power of the home along a local day (a point every 15 minutes), and its energy.
pub async fn day(State(state): State<AppState>, user: AuthUser, Query(q): Query<DayQuery>) -> ApiResult<Json<DayView>> {
    reads_energy(&state, &user).await?;
    let tz = state.cfg.timezone;
    let date = match q.date.as_deref() {
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| ApiError::bad_request("date: YYYY-MM-DD expected"))?,
        None => today(tz),
    };
    let from = midnight(date, tz);
    let until = midnight(date + Days::new(1), tz);
    let devices = devices::list(&state).await?;
    let measures = measures(&state, &devices).await?;
    let spans = spans(&state, &measures, from, until).await?;
    let day = date.format("%Y-%m-%d").to_string();
    let count = ((until - from) / BUCKET).max(1) as usize;
    let points = energy::curve(&measures, &spans, from, BUCKET, count);
    let lines = energy::lines(&measures, &spans, from, BUCKET, count);
    let mut totals = energy::daily(&measures, &spans, tz, std::slice::from_ref(&day)).remove(0);
    let tariffs = crate::api::price::tariffs(&state, q.installation_id).await?;
    let known = crate::api::price::colors(&state, date - Days::new(1), date).await?;
    totals.cost = crate::price::day_cost(&tariffs, &|d| known.get(&d).copied(), tz, date, &points, BUCKET);
    let linky_half_hours = linky_points(&state, from, until).await?;
    let mut one = [totals];
    with_linky(&state, &mut one, &measures, q.installation_id).await?;
    let [totals] = one;
    // No grid measure that day: its half hours come from Linky.
    if totals.source.is_some() && !linky_half_hours.is_empty() && points.iter().all(|p| p.flows.grid.is_none()) {
        let half = 1800;
        let count = ((until - from) / half).max(1) as usize;
        let solar: Vec<Option<f64>> = (0..count)
            .map(|i| {
                let values: Vec<f64> = points.iter().filter(|p| (p.ts - from) / half == i as i64).filter_map(|p| p.flows.solar).collect();
                (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
            })
            .collect();
        let points = (0..count)
            .map(|i| {
                let ts = from + i as i64 * half;
                let grid = linky_half_hours.iter().find(|p| p.ts == ts).map(|p| p.power);
                let home = grid.map(|g| g + solar[i].unwrap_or(0.0));
                energy::CurvePoint { ts, flows: energy::Flows { grid, solar: solar[i], battery: None, home } }
            })
            .collect();
        return Ok(Json(DayView { points, totals, date: day, bucket: half, source: Some("linky"), linky: vec![], lines: energy::Lines::default() }));
    }
    Ok(Json(DayView { points, totals, date: day, bucket: BUCKET, source: None, linky: linky_half_hours, lines }))
}

#[derive(Deserialize)]
pub struct DaysQuery {
    #[serde(default = "default_days")]
    pub days: u64,
    /// Whose prices the costs are at (the home by default).
    pub installation_id: Option<i64>,
}

fn default_days() -> u64 {
    30
}

/// The energy of the home day by day (local days, oldest first, today included). The days whose
/// detail is still kept are computed (and kept in `energy_days`); older ones come from what was
/// kept, so that the page goes back years.
pub async fn days(State(state): State<AppState>, user: AuthUser, Query(q): Query<DaysQuery>) -> ApiResult<Json<Vec<DayEnergy>>> {
    reads_energy(&state, &user).await?;
    let tz = state.cfg.timezone;
    let n = q.days.clamp(1, 5 * 366);
    let last = today(tz);
    let first = last - Days::new(n - 1);
    // The first day whose detail is complete: computed from it on.
    let history_days = crate::retention::get(&state.db, &state.cfg).await?.history_days;
    let deleted_before = crate::rollup::detail_from(&state.db).await?.unwrap_or(i64::MIN);
    let detail = crate::rollup::local_day((db::now() - history_days * 86_400).max(deleted_before), tz) + Days::new(1);
    let computed_from = first.max(detail);
    let label = |d: NaiveDate| d.format("%Y-%m-%d").to_string();
    let kept: HashMap<String, DayEnergy> = if first < computed_from {
        sqlx::query_as::<_, (String, String)>("SELECT day, data FROM energy_days WHERE day >= ? AND day < ?")
            .bind(label(first))
            .bind(label(computed_from))
            .fetch_all(&state.db)
            .await?
            .into_iter()
            .filter_map(|(day, data)| Some((day, serde_json::from_str(&data).ok()?)))
            .collect()
    } else {
        HashMap::new()
    };
    let mut out: Vec<DayEnergy> = (0..(computed_from - first).num_days().max(0) as u64)
        .map(|i| label(first + Days::new(i)))
        .map(|day| kept.get(&day).cloned().unwrap_or(DayEnergy { day, ..Default::default() }))
        .collect();
    if computed_from <= last {
        let days: Vec<String> = (0..=(last - computed_from).num_days() as u64).map(|i| label(computed_from + Days::new(i))).collect();
        let devices = devices::list(&state).await?;
        let measures = measures(&state, &devices).await?;
        let spans = spans(&state, &measures, midnight(computed_from, tz), midnight(last + Days::new(1), tz)).await?;
        let mut computed = energy::daily(&measures, &spans, tz, &days);
        // Each day at the prices of its moments.
        let tariffs = crate::api::price::tariffs(&state, q.installation_id).await?;
        let known = crate::api::price::colors(&state, computed_from - Days::new(1), last).await?;
        let color = |d: NaiveDate| known.get(&d).copied();
        for d in computed.iter_mut() {
            let Ok(date) = NaiveDate::parse_from_str(&d.day, "%Y-%m-%d") else { continue };
            let (from, until) = (midnight(date, tz), midnight(date + Days::new(1), tz));
            let points = energy::curve(&measures, &spans, from, BUCKET, ((until - from) / BUCKET).max(1) as usize);
            d.cost = crate::price::day_cost(&tariffs, &color, tz, date, &points, BUCKET);
        }
        // The past days are kept: they stay once their detail is deleted.
        let today_label = label(last);
        let mut tx = state.db.begin().await?;
        for d in computed.iter().filter(|d| d.day != today_label && (d.consumption.is_some() || d.production.is_some() || d.imported.is_some())) {
            sqlx::query("INSERT INTO energy_days (day, data) VALUES (?, ?) ON CONFLICT (day) DO UPDATE SET data = excluded.data")
                .bind(&d.day)
                .bind(serde_json::to_string(d).unwrap_or_default())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        out.extend(computed);
    }
    let devices = devices::list(&state).await?;
    let measures = measures(&state, &devices).await?;
    with_linky(&state, &mut out, &measures, q.installation_id).await?;
    Ok(Json(out))
}

#[derive(Serialize)]
pub struct RangeView {
    /// The first local day the home has an energy measure of: the periods offered stop there.
    pub first_day: Option<String>,
}

/// How far back the energy of the home goes.
pub async fn range(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<RangeView>> {
    reads_energy(&state, &user).await?;
    let tz = state.cfg.timezone;
    let devices = devices::list(&state).await?;
    let measures = measures(&state, &devices).await?;
    let mut first: Option<NaiveDate> =
        sqlx::query_scalar::<_, Option<String>>("SELECT MIN(day) FROM energy_days").fetch_one(&state.db).await?.and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok());
    for m in &measures {
        if let Some(ts) = crate::rollup::device_oldest(&state.db, m.device_id).await? {
            let day = crate::rollup::local_day(ts, tz);
            first = Some(first.map_or(day, |f| f.min(day)));
        }
    }
    // Linky's days count too: with Linky alone, they are the whole history.
    if linky::usage(&state).await? != Usage::None {
        if let Some(prm) = linky::prm(&state).await? {
            if let Some(day) = db::linky_first_day(&state.db, &prm).await?.and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()) {
                first = Some(first.map_or(day, |f| f.min(day)));
            }
        }
    }
    Ok(Json(RangeView { first_day: first.map(|d| d.format("%Y-%m-%d").to_string()) }))
}

#[derive(Deserialize)]
pub struct HistoryQuery {
    #[serde(default = "crate::api::default_hours")]
    pub hours: i64,
    #[serde(default = "default_points")]
    pub points: i64,
    /// A period instead of the last hours (timestamps), e.g. a local day.
    pub from: Option<i64>,
    pub until: Option<i64>,
    /// Seconds per point (default: the period divided by `points`).
    pub bucket: Option<i64>,
}

fn default_points() -> i64 {
    96
}

/// The zone an Airzone device stands for: (installation, system, zone).
fn zone_of(device: &db::Device) -> Option<(i64, i64, i64)> {
    let inst = device.installation_id.filter(|_| device.source == "airzone")?;
    match device.source_ref.split('/').collect::<Vec<_>>()[..] {
        [_, system, zone] => Some((inst, system.parse().ok()?, zone.parse().ok()?)),
        _ => None,
    }
}

/// The readings of a zone as the samples of its device (fields of `climate.zone@1`).
async fn zone_samples(db: &db::Db, device_id: i64, (inst, system, zone): (i64, i64, i64), from: i64, until: i64) -> ApiResult<Vec<db::DeviceSample>> {
    let mut out = vec![];
    for r in db::readings(db, inst, system, zone, from).await?.into_iter().filter(|r| r.ts < until) {
        let fields = [("room_temp", r.room_temp), ("humidity", r.humidity.filter(|h| *h > 0).map(|h| h as f64)), ("setpoint", r.setpoint)];
        for (field, value) in fields {
            if let Some(value) = value {
                out.push(db::DeviceSample { device_id, ts: r.ts, field: field.into(), value });
            }
        }
    }
    Ok(out)
}

/// A device with a history, and the fields it has one of.
#[derive(Serialize)]
pub struct Charted {
    pub device_id: i64,
    pub fields: Vec<String>,
}

/// The devices this user sees that have a history, with its fields: what a chart can show.
pub async fn charted(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<Charted>>> {
    let access = Access::of(&state.db, &user).await?;
    let since = db::now() - 3 * 86_400;
    let devices = db::list_devices(&state.db).await?;
    let mut by_device: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    for (id, field) in db::charted_fields(&state.db, since).await? {
        by_device.entry(id).or_default().push(field);
    }
    for (inst, system, zone, temp, humidity, setpoint) in db::charted_zones(&state.db, since).await? {
        let reference = format!("{inst}/{system}/{zone}");
        if let Some(d) = devices.iter().find(|d| d.source == "airzone" && d.source_ref == reference) {
            let fields = [("room_temp", temp), ("humidity", humidity), ("setpoint", setpoint)];
            by_device.entry(d.id).or_default().extend(fields.into_iter().filter(|(_, has)| *has).map(|(f, _)| f.to_string()));
        }
    }
    Ok(Json(
        by_device
            .into_iter()
            .filter(|(id, fields)| !fields.is_empty() && devices.iter().find(|d| d.id == *id).is_some_and(|d| d.installation_id.is_none_or(|i| access.can_view(i))))
            .map(|(device_id, fields)| Charted { device_id, fields })
            .collect(),
    ))
}

#[derive(Serialize)]
pub struct HistoryView {
    /// Seconds per point.
    pub bucket: i64,
    /// Per field of the state: `[start of the bucket, value]`, the mean over the bucket (the last
    /// value for a counter). Buckets without a reading are left out.
    pub series: BTreeMap<String, Vec<(i64, f64)>>,
    /// The oldest point of the device: the periods a client offers stop there.
    pub oldest: Option<i64>,
}

/// The longest period a curve covers: five years and a bit.
const LONGEST: i64 = 5 * 366 * 86_400;

/// The history of a device: every number of its state, over the last hours or a given period.
pub async fn device_history(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Query(q): Query<HistoryQuery>) -> ApiResult<Json<HistoryView>> {
    let device = db::device_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("device"))?;
    if let Some(inst) = device.installation_id {
        Access::of(&state.db, &user).await?.view(inst)?;
    }
    let (from, until, bucket) = match (q.from, q.until) {
        (Some(from), Some(until)) => {
            if until <= from {
                return Err(ApiError::bad_request("until must come after from"));
            }
            let span = (until - from).min(LONGEST);
            let bucket = q.bucket.unwrap_or(span / q.points.clamp(6, 500)).clamp(60, span);
            (from, from + span, bucket)
        }
        (None, None) => {
            let span = q.hours.clamp(1, LONGEST / 3600) * 3600;
            let bucket = q.bucket.unwrap_or(span / q.points.clamp(6, 500)).max(60);
            let now = db::now();
            // Days start at local midnight, as the daily summaries do.
            let start = if bucket >= 86_400 {
                midnight(chrono::DateTime::from_timestamp(now - span, 0).unwrap_or_default().with_timezone(&state.cfg.timezone).date_naive(), state.cfg.timezone)
            } else {
                (now - span).div_euclid(bucket) * bucket
            };
            (start, now + 1, bucket)
        }
        _ => return Err(ApiError::bad_request("from and until go together")),
    };
    let (samples, oldest) = match zone_of(&device) {
        // An Airzone zone keeps its own history: its temperature, humidity and setpoint.
        Some((inst, system, zone)) => (zone_samples(&state.db, id, (inst, system, zone), from, until).await?, None),
        // The summary that fits the bucket: a curve over years reads days, not every few minutes.
        None => (
            crate::rollup::device_points(&state.db, state.cfg.timezone, id, from, until, crate::rollup::Level::for_bucket(bucket)).await?,
            crate::rollup::device_oldest(&state.db, id).await?,
        ),
    };
    // Per field and bucket: (sum, count, last).
    let mut acc: BTreeMap<String, BTreeMap<i64, (f64, u32, f64)>> = BTreeMap::new();
    for s in samples {
        // Two hours of slack: a local day lasts 23 or 25 hours when the clocks change.
        let slack = if bucket >= 86_400 { 7200 } else { 0 };
        let b = from + (s.ts - from + slack).div_euclid(bucket) * bucket;
        let e = acc.entry(s.field).or_default().entry(b).or_insert((0.0, 0, 0.0));
        e.0 += s.value;
        e.1 += 1;
        e.2 = s.value;
    }
    let series = acc
        .into_iter()
        .map(|(field, buckets)| {
            let counter = crate::traits::is_counter(&field);
            let points = buckets.into_iter().map(|(b, (sum, n, last))| (b, if counter { last } else { (sum / n as f64 * 100.0).round() / 100.0 })).collect();
            (field, points)
        })
        .collect();
    Ok(Json(HistoryView { bucket, series, oldest }))
}

#[derive(Deserialize)]
pub struct PeriodQuery {
    /// How many local days, ending on `end` (included).
    pub days: u64,
    /// "YYYY-MM-DD", today by default.
    pub end: Option<String>,
    /// Seconds per point, in whole hours; by default the step of `period_bucket`.
    pub bucket: Option<i64>,
}

/// A point of the curve of a period: the mean power of each role over its bucket.
#[derive(Serialize, Clone, Default)]
pub struct PeriodPoint {
    pub ts: i64,
    #[serde(flatten)]
    pub flows: energy::Flows,
    /// The highest hourly power of the home in the bucket (a week's points).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peak: Option<f64>,
    /// Linky's mean power over the bucket, when it backs up the grid: shown on demand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linky: Option<f64>,
    /// The grid figure comes from Linky (no grid measure then).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub filled: bool,
}

#[derive(Serialize)]
pub struct PeriodView {
    pub from: String,
    pub until: String,
    /// Seconds per point: 2 h up to a week, 6 h up to a month, a week beyond.
    pub bucket: i64,
    pub points: Vec<PeriodPoint>,
    /// The consumption line by line, a value per point (none for the hours from Linky).
    pub lines: energy::Lines,
}

/// The step of the curve of a period of `days` days: points enough to read, the rhythm of the day
/// kept up to a month.
pub fn period_bucket(days: u64) -> i64 {
    match days {
        0..=1 => BUCKET,
        2..=7 => 2 * 3600,
        8..=31 => 6 * 3600,
        _ => 7 * 86_400,
    }
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, n) = values.fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
    (n > 0).then(|| (sum / n as f64 * 10.0).round() / 10.0)
}

/// The power of the home over a period of several days, from the hourly summaries of its measures
/// (the detail for the recent hours); the hours without a grid measure from Linky when it fills
/// the grid.
pub async fn period(State(state): State<AppState>, user: AuthUser, Query(q): Query<PeriodQuery>) -> ApiResult<Json<PeriodView>> {
    reads_energy(&state, &user).await?;
    let tz = state.cfg.timezone;
    let n = q.days.clamp(1, 366);
    let end = match q.end.as_deref() {
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| ApiError::bad_request("end: YYYY-MM-DD expected"))?,
        None => today(tz),
    };
    let first = end - Days::new(n - 1);
    let (from, until) = (midnight(first, tz), midnight(end + Days::new(1), tz));
    let devices = devices::list(&state).await?;
    let measures = measures(&state, &devices).await?;
    let mut samples = vec![];
    for m in &measures {
        samples.extend(crate::rollup::device_points(&state.db, tz, m.device_id, from - 2 * 3600, until, crate::rollup::Level::Hourly).await?);
    }
    samples.sort_by_key(|s| (s.device_id, s.ts));
    let spans = energy::spans(&samples, 2 * 3600);
    let hour = 3600;
    let hours = ((until - from) / hour).max(1) as usize;
    let hourly_lines = energy::lines(&measures, &spans, from, hour, hours);
    let mut points: Vec<PeriodPoint> =
        energy::curve(&measures, &spans, from, hour, hours).into_iter().map(|p| PeriodPoint { ts: p.ts, flows: p.flows, ..Default::default() }).collect();
    // Linky by the hour: what backs up the grid, and the hours it fills.
    let usage = linky::usage(&state).await?;
    let half_hours = linky_points(&state, from, until).await?;
    if !half_hours.is_empty() {
        let mut by_hour: BTreeMap<i64, Vec<f64>> = BTreeMap::new();
        for p in &half_hours {
            by_hour.entry(p.ts - (p.ts - from).rem_euclid(hour)).or_default().push(p.power);
        }
        for p in points.iter_mut() {
            let Some(l) = by_hour.get(&p.ts).and_then(|v| mean(v.iter().copied())) else { continue };
            p.linky = Some(l);
            if p.flows.grid.is_none() && usage != Usage::None {
                p.flows.grid = Some(l);
                p.flows.home = Some(l + p.flows.solar.unwrap_or(0.0));
                p.filled = true;
            }
        }
    }
    let bucket = q.bucket.map_or(period_bucket(n), |b| b.clamp(hour, 31 * 86_400) / hour * hour).max(hour);
    let per = ((bucket / hour) as usize).max(1);
    let means = |values: &[Option<f64>]| -> Vec<Option<f64>> { values.chunks(per).map(|c| mean(c.iter().flatten().copied())).collect() };
    let lines = energy::Lines {
        consumers: hourly_lines.consumers.into_iter().map(|c| energy::ConsumerCurve { power: means(&c.power), consumer: c.consumer }).collect(),
        other: means(&hourly_lines.other),
    };
    let out: Vec<PeriodPoint> = points
        .chunks(per)
        .map(|chunk| {
            let pick = |f: &dyn Fn(&PeriodPoint) -> Option<f64>| mean(chunk.iter().filter_map(f));
            PeriodPoint {
                ts: chunk[0].ts,
                flows: energy::Flows { grid: pick(&|p| p.flows.grid), solar: pick(&|p| p.flows.solar), battery: pick(&|p| p.flows.battery), home: pick(&|p| p.flows.home) },
                peak: (bucket >= 86_400)
                    .then(|| chunk.iter().filter_map(|p| p.flows.home.or(p.flows.grid)).fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v)))))
                    .flatten(),
                linky: pick(&|p| p.linky),
                filled: chunk.iter().any(|p| p.filled) && chunk.iter().all(|p| p.filled || p.flows.grid.is_none()),
            }
        })
        .collect();
    let label = |d: NaiveDate| d.format("%Y-%m-%d").to_string();
    Ok(Json(PeriodView { from: label(first), until: label(end), bucket, points: out, lines }))
}

#[derive(Deserialize)]
pub struct LinkyUsageInput {
    /// "grid" | "grid_backup" | "none".
    pub role: String,
}

/// What Linky stands for on the energy page (administrators).
pub async fn set_linky_usage(State(state): State<AppState>, _admin: crate::auth::AdminUser, Json(input): Json<LinkyUsageInput>) -> ApiResult<Json<serde_json::Value>> {
    let usage = match input.role.as_str() {
        "grid" => Usage::Grid,
        "grid_backup" => Usage::GridBackup,
        "none" => Usage::None,
        _ => return Err(ApiError::bad_request("role: grid, grid_backup or none")),
    };
    linky::set_usage(&state, usage).await?;
    Ok(Json(serde_json::json!({ "role": linky::usage(&state).await?.as_str() })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_of_a_period_keeps_points_enough() {
        assert_eq!(period_bucket(1), 900);
        assert_eq!(period_bucket(7), 7200, "7 days: 84 points");
        assert_eq!(period_bucket(30), 21_600, "30 days: 120 points, the rhythm of the day kept");
        assert_eq!(period_bucket(365), 604_800, "a year: a point a week");
    }
}
