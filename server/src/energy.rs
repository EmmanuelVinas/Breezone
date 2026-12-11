//! Energy of the home, from the history of its energy measures and their role (ADR 0013).
//!
//! * `grid`: the whole home at the meter. Positive power is drawn from the grid, `energy_in` is
//!   imported, `energy_out` exported.
//! * `solar`: a production. Its sign depends on how the clamp is fitted, so its size is used.
//! * `battery`: positive power charges it, `energy_in` is charged, `energy_out` discharged.
//! * `consumption`: what a device or a room uses (size, like the production).
//!
//! The home uses what the grid gives, plus the production and the battery discharge, minus the
//! battery charge. Without a grid meter it is the sum of the consumption measures.
//!
//! Each history point stands for the time since the previous one of the same device (its power is
//! the mean over that time), at most `max_span` seconds: a longer gap is time the device was not
//! read, and counts for nothing. The energy of a span comes from the meter's counters when the
//! device has them, else from the mean power.

use crate::db::{Db, DeviceSample};
use crate::devices::DeviceView;
use chrono::{TimeZone, Utc};
use chrono_tz::Tz;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Grid,
    /// The whole home at the meter too, counted only for the days the grid measure has nothing.
    GridBackup,
    Solar,
    Battery,
    Consumption,
}

impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "grid" => Some(Role::Grid),
            "grid_backup" => Some(Role::GridBackup),
            "solar" => Some(Role::Solar),
            "battery" => Some(Role::Battery),
            "consumption" => Some(Role::Consumption),
            _ => None,
        }
    }
}

/// What a consumption measure measures, as shown in the breakdown.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Consumer {
    pub name: String,
    /// The measured device, or room; neither for a measure that stands for itself.
    pub device_id: Option<i64>,
    pub room_id: Option<i64>,
}

/// An energy measure of the home.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    pub device_id: i64,
    pub role: Role,
    /// For a consumption measure.
    pub consumer: Option<Consumer>,
}

/// Fields of the history read here.
pub const FIELDS: &[&str] = &["power", "energy_in", "energy_out"];

/// The time a device was read between two history points, and what it gave.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub device_id: i64,
    pub start: i64,
    pub end: i64,
    /// Mean power (W), signed as the device gives it.
    pub power: f64,
    /// kWh in and out.
    pub energy_in: f64,
    pub energy_out: f64,
}

impl Span {
    fn mid(&self) -> i64 {
        self.start + (self.end - self.start) / 2
    }
}

#[derive(Default, Clone, Copy)]
struct Point {
    ts: i64,
    power: Option<f64>,
    energy_in: Option<f64>,
    energy_out: Option<f64>,
}

/// Counters going down (a reset) or jumping beyond this give nothing for the span (kWh/h).
const MAX_KWH_PER_HOUR: f64 = 100.0;

fn delta(prev: Option<f64>, cur: Option<f64>, hours: f64) -> Option<f64> {
    let d = cur? - prev?;
    Some(if d >= 0.0 && d <= MAX_KWH_PER_HOUR * hours { d } else { 0.0 })
}

/// The spans of each device, from its history (sorted by device then time).
pub fn spans(samples: &[DeviceSample], max_span: i64) -> Vec<Span> {
    let mut points: Vec<(i64, Point)> = vec![];
    for s in samples {
        if points.last().is_none_or(|(d, p)| *d != s.device_id || p.ts != s.ts) {
            points.push((s.device_id, Point { ts: s.ts, ..Default::default() }));
        }
        let p = &mut points.last_mut().expect("pushed above").1;
        match s.field.as_str() {
            "power" => p.power = Some(s.value),
            "energy_in" => p.energy_in = Some(s.value),
            "energy_out" => p.energy_out = Some(s.value),
            _ => {}
        }
    }
    let mut out = vec![];
    for w in points.windows(2) {
        let ((d0, a), (d1, b)) = (w[0], w[1]);
        let secs = b.ts - a.ts;
        if d0 != d1 || secs <= 0 || secs > max_span {
            continue;
        }
        let hours = secs as f64 / 3600.0;
        let counted_in = delta(a.energy_in, b.energy_in, hours);
        let counted_out = delta(a.energy_out, b.energy_out, hours);
        let (energy_in, energy_out) = match (counted_in, counted_out, b.power) {
            (Some(i), o, _) => (i, o.unwrap_or(0.0)),
            (None, _, Some(p)) => {
                let kwh = p * hours / 1000.0;
                (kwh.max(0.0), (-kwh).max(0.0))
            }
            _ => continue,
        };
        let power = b.power.unwrap_or((energy_in - energy_out) * 1000.0 / hours);
        out.push(Span { device_id: d1, start: a.ts, end: b.ts, power, energy_in, energy_out });
    }
    out
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    // `+ 0.0` turns −0 into 0.
    (v * f).round() / f + 0.0
}

/// Power of the home at a moment (W), each role summed over its measures; `None` for a role the
/// home has no measure of.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Flows {
    /// Drawn from the grid (negative: returned to it).
    pub grid: Option<f64>,
    pub solar: Option<f64>,
    /// Charging (negative: discharging).
    pub battery: Option<f64>,
    /// Used by the home.
    pub home: Option<f64>,
}

fn flows(measures: &[Measure], power: impl Fn(i64) -> Option<f64>) -> Flows {
    let sum = |role: Role, size: bool| -> Option<f64> {
        let values: Vec<f64> = measures.iter().filter(|m| m.role == role).filter_map(|m| power(m.device_id)).collect();
        (!values.is_empty()).then(|| values.iter().map(|v| if size { v.abs() } else { *v }).sum())
    };
    let grid = sum(Role::Grid, false);
    let solar = sum(Role::Solar, true);
    let battery = sum(Role::Battery, false);
    let home = match grid {
        Some(g) => Some((g + solar.unwrap_or(0.0) - battery.unwrap_or(0.0)).max(0.0)),
        None => sum(Role::Consumption, true),
    };
    let r = |v: Option<f64>| v.map(|v| round(v, 1));
    Flows { grid: r(grid), solar: r(solar), battery: r(battery), home: r(home) }
}

/// The power of one consumer now (W).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConsumerPower {
    #[serde(flatten)]
    pub consumer: Consumer,
    pub power: f64,
    /// When its power was measured, when that is not now (a meter of the cloud that tells the
    /// last half hour late): it is then left out of what the home uses now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured_at: Option<i64>,
}

/// A power measured longer ago than this (seconds) is not the power of now.
pub const LIVE_AGE: i64 = 300;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Live {
    #[serde(flatten)]
    pub flows: Flows,
    /// Largest first.
    pub consumers: Vec<ConsumerPower>,
    /// What the home uses beyond its consumption measures (with a grid meter).
    pub other: Option<f64>,
}

/// The consumers, each once (two measures of the same room add up), with the devices that make
/// each.
fn group<T>(measures: &[Measure], value: impl Fn(&Measure) -> Option<f64>, make: impl Fn(Consumer, f64, &[i64]) -> T) -> Vec<T> {
    let mut groups: Vec<(Consumer, f64, Vec<i64>)> = vec![];
    for m in measures.iter().filter(|m| m.role == Role::Consumption) {
        let (Some(c), Some(v)) = (&m.consumer, value(m)) else {
            continue;
        };
        match groups.iter_mut().find(|(g, _, _)| (g.device_id.is_some() || g.room_id.is_some()) && g.device_id == c.device_id && g.room_id == c.room_id) {
            Some((_, total, ids)) => {
                *total += v;
                ids.push(m.device_id);
            }
            None => groups.push((c.clone(), v, vec![m.device_id])),
        }
    }
    groups.sort_by(|a, b| b.1.total_cmp(&a.1));
    groups.into_iter().map(|(c, v, ids)| make(c, v, &ids)).collect()
}

/// The home now, from the current power of its measures; `measured_at`: when a device measured
/// its power, when it tells it (else now). A consumer measured more than [`LIVE_AGE`] ago is
/// shown with its time and left out of what the rest of the home uses.
pub fn live(measures: &[Measure], power: impl Fn(i64) -> Option<f64>, measured_at: impl Fn(i64) -> Option<i64>, now: i64) -> Live {
    let flows = flows(measures, &power);
    let old = |id: i64| measured_at(id).filter(|t| now - t > LIVE_AGE);
    let consumers = group(
        measures,
        |m| power(m.device_id).map(f64::abs),
        |consumer, p, ids| ConsumerPower { consumer, power: round(p, 1), measured_at: ids.iter().filter_map(|id| old(*id)).min() },
    );
    let now_used: f64 = consumers.iter().filter(|c| c.measured_at.is_none()).map(|c| c.power).sum();
    let other = flows.grid.and(flows.home).map(|h| round((h - now_used).max(0.0), 1));
    Live { flows, consumers, other }
}

/// A point of the curve of a day: the mean power of each role over its bucket.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CurvePoint {
    /// Start of the bucket.
    pub ts: i64,
    #[serde(flatten)]
    pub flows: Flows,
}

/// Per bucket and device: (power × seconds, seconds), from the spans whose middle falls in it.
fn buckets(spans: &[Span], from: i64, bucket: i64, count: usize) -> Vec<BTreeMap<i64, (f64, f64)>> {
    let mut acc: Vec<BTreeMap<i64, (f64, f64)>> = vec![BTreeMap::new(); count];
    for s in spans {
        let i = (s.mid() - from).div_euclid(bucket);
        if i < 0 || i as usize >= count {
            continue;
        }
        let secs = (s.end - s.start) as f64;
        let e = acc[i as usize].entry(s.device_id).or_default();
        e.0 += s.power * secs;
        e.1 += secs;
    }
    acc
}

fn mean_power(devices: &BTreeMap<i64, (f64, f64)>, id: i64) -> Option<f64> {
    devices.get(&id).filter(|(_, secs)| *secs > 0.0).map(|(ws, secs)| ws / secs)
}

/// Mean power of each role per bucket of `bucket` seconds from `from`, `count` buckets. A bucket
/// without any reading has no values.
pub fn curve(measures: &[Measure], spans: &[Span], from: i64, bucket: i64, count: usize) -> Vec<CurvePoint> {
    buckets(spans, from, bucket, count)
        .into_iter()
        .enumerate()
        .map(|(i, devices)| CurvePoint { ts: from + i as i64 * bucket, flows: flows(measures, |id| mean_power(&devices, id)) })
        .collect()
}

/// The power of one consumer along a curve, a value per point (W).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConsumerCurve {
    #[serde(flatten)]
    pub consumer: Consumer,
    pub power: Vec<Option<f64>>,
}

/// The consumption of the home line by line along a curve, a value per point.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Lines {
    /// The most used first over the curve.
    pub consumers: Vec<ConsumerCurve>,
    /// What the home used beyond its consumption measures (with a grid meter).
    pub other: Vec<Option<f64>>,
}

/// The consumers along the curve of `curve` (same buckets): each consumer once (two measures of
/// the same room add up), and the rest of the home.
pub fn lines(measures: &[Measure], spans: &[Span], from: i64, bucket: i64, count: usize) -> Lines {
    let acc = buckets(spans, from, bucket, count);
    let mut groups: Vec<(Consumer, Vec<i64>)> = vec![];
    for m in measures.iter().filter(|m| m.role == Role::Consumption) {
        let Some(c) = &m.consumer else { continue };
        match groups.iter_mut().find(|(g, _)| (g.device_id.is_some() || g.room_id.is_some()) && g.device_id == c.device_id && g.room_id == c.room_id) {
            Some((_, ids)) => ids.push(m.device_id),
            None => groups.push((c.clone(), vec![m.device_id])),
        }
    }
    if groups.is_empty() {
        return Lines::default();
    }
    let mut consumers: Vec<ConsumerCurve> = groups
        .into_iter()
        .map(|(consumer, ids)| {
            let power = acc
                .iter()
                .map(|devices| {
                    let values: Vec<f64> = ids.iter().filter_map(|id| mean_power(devices, *id)).collect();
                    (!values.is_empty()).then(|| round(values.iter().map(|v| v.abs()).sum(), 1))
                })
                .collect();
            ConsumerCurve { consumer, power }
        })
        .collect();
    let used = |c: &ConsumerCurve| c.power.iter().flatten().sum::<f64>();
    consumers.sort_by(|a, b| used(b).total_cmp(&used(a)));
    let other = acc
        .iter()
        .enumerate()
        .map(|(i, devices)| {
            let f = flows(measures, |id| mean_power(devices, id));
            let measured: f64 = consumers.iter().filter_map(|c| c.power[i]).sum();
            // Readings a little apart can put the measures above the home: nothing else then.
            f.grid.and(f.home).map(|h| round((h - measured).max(0.0), 1))
        })
        .collect();
    Lines { consumers, other }
}

/// Energy of one consumer over a day (kWh).
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct ConsumerEnergy {
    #[serde(flatten)]
    pub consumer: Consumer,
    pub energy: f64,
}

/// Energy of one measure over a day (kWh), as its counters give it.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct DeviceEnergy {
    pub device_id: i64,
    pub energy_in: f64,
    pub energy_out: f64,
}

/// Energy of the home over a local day (kWh); `None` for what the home has no measure of.
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
pub struct DayEnergy {
    /// "YYYY-MM-DD".
    pub day: String,
    pub imported: Option<f64>,
    pub exported: Option<f64>,
    pub production: Option<f64>,
    pub charged: Option<f64>,
    pub discharged: Option<f64>,
    /// Used by the home.
    pub consumption: Option<f64>,
    /// Production used on the spot (not returned to the grid).
    pub self_consumed: Option<f64>,
    /// Largest first.
    pub consumers: Vec<ConsumerEnergy>,
    /// What the home used beyond its consumption measures (with a grid meter).
    pub other: Option<f64>,
    pub devices: Vec<DeviceEnergy>,
    /// What the day cost, with a tariff of the electricity (`price`).
    #[serde(default)]
    pub cost: Option<crate::price::DayCost>,
    /// "linky": the grid measure had nothing that day, its figures come from Linky.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// What Linky counted drawn from the grid that day (kWh), when it fills or backs up the grid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linky: Option<f64>,
}

fn day_of(ts: i64, tz: Tz) -> Option<String> {
    Utc.timestamp_opt(ts, 0).single().map(|t| t.with_timezone(&tz).format("%Y-%m-%d").to_string())
}

/// Energy of each local day in `days` (in this order), from the spans of the measures.
pub fn daily(measures: &[Measure], spans: &[Span], tz: Tz, days: &[String]) -> Vec<DayEnergy> {
    // Per day and device: (in, out).
    let mut per_day: BTreeMap<String, BTreeMap<i64, (f64, f64)>> = BTreeMap::new();
    for s in spans {
        let Some(day) = day_of(s.mid(), tz) else {
            continue;
        };
        let e = per_day.entry(day).or_default().entry(s.device_id).or_default();
        e.0 += s.energy_in;
        e.1 += s.energy_out;
    }
    let has = |role: Role| measures.iter().any(|m| m.role == role);
    let r3 = |v: f64| round(v, 3);
    days.iter()
        .map(|day| {
            let devices = per_day.get(day).cloned().unwrap_or_default();
            let total = |role: Role, pick: &dyn Fn((f64, f64)) -> f64| -> Option<f64> {
                has(role).then(|| measures.iter().filter(|m| m.role == role).filter_map(|m| devices.get(&m.device_id)).map(|e| pick(*e)).sum())
            };
            let imported = total(Role::Grid, &|e| e.0);
            let exported = total(Role::Grid, &|e| e.1);
            let production = total(Role::Solar, &|e| e.0.max(e.1));
            let charged = total(Role::Battery, &|e| e.0);
            let discharged = total(Role::Battery, &|e| e.1);
            let consumers = group(measures, |m| devices.get(&m.device_id).map(|e| e.0.max(e.1)), |consumer, kwh, _| ConsumerEnergy { consumer, energy: r3(kwh) });
            let measured: f64 = consumers.iter().map(|c| c.energy).sum();
            let consumption = match imported {
                Some(i) => Some((i - exported.unwrap_or(0.0) + production.unwrap_or(0.0) + discharged.unwrap_or(0.0) - charged.unwrap_or(0.0)).max(0.0)),
                None => has(Role::Consumption).then_some(measured),
            };
            DayEnergy {
                day: day.clone(),
                imported: imported.map(r3),
                exported: exported.map(r3),
                self_consumed: production.map(|p| r3((p - exported.unwrap_or(0.0)).max(0.0))),
                production: production.map(r3),
                charged: charged.map(r3),
                discharged: discharged.map(r3),
                other: imported.and(consumption).map(|c| r3((c - measured).max(0.0))),
                consumption: consumption.map(r3),
                consumers,
                devices: measures
                    .iter()
                    .filter_map(|m| devices.get(&m.device_id).map(|e| DeviceEnergy { device_id: m.device_id, energy_in: r3(e.0), energy_out: r3(e.1) }))
                    .collect(),
                cost: None,
                source: None,
                linky: None,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------
// The measures of the home, from its devices
// ---------------------------------------------------------------------------------------

fn is_inverter(d: &DeviceView) -> bool {
    d.traits.iter().any(|t| t == "solar.inverter@1")
}

fn is_charger(d: &DeviceView) -> bool {
    d.traits.iter().any(|t| t == "ev.charger@1")
}

/// The role a measure has on the energy page. A solar inverter is a production without being told,
/// a charger a consumption; a measure of a solar inverter (a meter on its line) is a production whatever role it was given.
fn effective_role(d: &DeviceView, by_id: &HashMap<i64, &DeviceView>) -> Option<Role> {
    let of_inverter = d.measures.device_id.and_then(|id| by_id.get(&id)).is_some_and(|t| is_inverter(t));
    match d.role.as_deref().and_then(Role::parse) {
        Some(Role::Consumption) if of_inverter => Some(Role::Solar),
        Some(role) => Some(role),
        None if is_inverter(d) => Some(Role::Solar),
        // A charger is a consumption without being told, unless another measure (a meter on its
        // line) measures it: it is then counted through that one.
        None if is_charger(d) && !by_id.values().any(|o| o.id != d.id && o.measures.device_id == Some(d.id)) => Some(Role::Consumption),
        None => None,
    }
}

/// The energy measures of the home, with what each consumption measures. An inverter measured by
/// another production measure counts once, through that measure (its meter is read more often).
/// A production measure that does not say what it measures may measure the inverters too: they are
/// then left out, unless they were explicitly given the role of a production (another installation).
pub fn measures(devices: &[DeviceView], rooms: &HashMap<i64, String>) -> Vec<Measure> {
    let names: HashMap<i64, &str> = devices.iter().map(|d| (d.id, d.name.as_str())).collect();
    let by_id: HashMap<i64, &DeviceView> = devices.iter().map(|d| (d.id, d)).collect();
    let covered: Vec<i64> = devices
        .iter()
        .filter(|d| effective_role(d, &by_id) == Some(Role::Solar))
        .filter_map(|d| d.measures.device_id.filter(|t| *t != d.id && by_id.get(t).is_some_and(|t| is_inverter(t))))
        .collect();
    let meter_of_all = devices
        .iter()
        .any(|d| !is_inverter(d) && d.measures.device_id.is_none() && d.traits.iter().any(|t| t == "energy.power@1") && effective_role(d, &by_id) == Some(Role::Solar));
    devices
        .iter()
        .filter(|d| d.traits.iter().any(|t| t == "energy.power@1"))
        .filter(|d| !covered.contains(&d.id))
        .filter(|d| !(meter_of_all && is_inverter(d) && d.role.is_none()))
        .filter_map(|d| {
            let role = effective_role(d, &by_id)?;
            let consumer = (role == Role::Consumption).then(|| {
                let target = d.measures.device_id.and_then(|id| names.get(&id).map(|n| n.to_string()));
                let room = d.measures.room_id.and_then(|id| rooms.get(&id).cloned());
                Consumer { name: d.measures.label.clone().or(target).or(room).unwrap_or_else(|| d.name.clone()), device_id: d.measures.device_id, room_id: d.measures.room_id }
            });
            Some(Measure { device_id: d.id, role, consumer })
        })
        .collect()
}

#[derive(Serialize)]
pub struct Roles {
    pub grid: bool,
    pub solar: bool,
    pub battery: bool,
    pub consumption: bool,
}

pub fn roles(measures: &[Measure]) -> Roles {
    let has = |r| measures.iter().any(|m| m.role == r);
    Roles { grid: has(Role::Grid), solar: has(Role::Solar), battery: has(Role::Battery), consumption: has(Role::Consumption) }
}

#[derive(Serialize)]
pub struct LiveView {
    /// The roles the home has a measure of: the page shows only their blocks.
    pub roles: Roles,
    /// What Linky stands for ("grid": the grid itself, no live figure; "grid_backup"), if linked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linky: Option<&'static str>,
    #[serde(flatten)]
    pub live: Live,
}

/// The home now, from the last reading of these devices.
pub async fn live_of(db: &Db, devices: &[DeviceView]) -> sqlx::Result<LiveView> {
    let rooms: HashMap<i64, String> = crate::db::list_rooms(db).await?.into_iter().map(|r| (r.id, r.name)).collect();
    let measures = measures(devices, &rooms);
    let power: HashMap<i64, f64> = devices.iter().filter(|d| d.available).filter_map(|d| Some((d.id, d.state.get("power")?.as_f64()?))).collect();
    let measured_at: HashMap<i64, i64> = devices.iter().filter_map(|d| Some((d.id, d.state.get("measured_at")?.as_f64()? as i64))).collect();
    let live = live(&measures, |id| power.get(&id).copied(), |id| measured_at.get(&id).copied(), crate::db::now());
    Ok(LiveView { roles: roles(&measures), linky: None, live })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(device_id: i64, ts: i64, field: &str, value: f64) -> DeviceSample {
        DeviceSample { device_id, ts, field: field.into(), value }
    }

    fn measure(device_id: i64, role: Role) -> Measure {
        Measure { device_id, role, consumer: None }
    }

    fn consumer(device_id: i64, name: &str, room_id: Option<i64>) -> Measure {
        Measure { device_id, role: Role::Consumption, consumer: Some(Consumer { name: name.into(), device_id: None, room_id }) }
    }

    // 2026-11-09 00:00 in Paris (UTC+1).
    const DAY: i64 = 1_794_178_800;

    #[test]
    fn counters_give_the_energy_else_the_mean_power() {
        let samples = vec![
            // A meter: 0.5 kWh in, 0.1 kWh out over 300 s.
            sample(1, DAY, "energy_in", 10.0),
            sample(1, DAY, "energy_out", 2.0),
            sample(1, DAY, "power", 100.0),
            sample(1, DAY + 300, "energy_in", 10.5),
            sample(1, DAY + 300, "energy_out", 2.1),
            sample(1, DAY + 300, "power", 4800.0),
            // A gap: not read for an hour, counts for nothing.
            sample(1, DAY + 3900, "energy_in", 20.0),
            // A plug without counters: 1200 W for 600 s = 0.2 kWh, then a reading back.
            sample(2, DAY, "power", 0.0),
            sample(2, DAY + 600, "power", 1200.0),
            sample(2, DAY + 900, "power", -400.0),
        ];
        let s = spans(&samples, 600);
        assert_eq!(s.len(), 3, "{s:?}");
        assert_eq!((s[0].energy_in, round(s[0].energy_out, 3), s[0].power), (0.5, 0.1, 4800.0));
        assert_eq!((round(s[1].energy_in, 3), s[1].energy_out), (0.2, 0.0));
        assert_eq!((s[2].energy_in, round(s[2].energy_out, 4)), (0.0, 0.0333));
    }

    #[test]
    fn a_counter_reset_gives_nothing() {
        let samples = vec![sample(1, DAY, "energy_in", 900.0), sample(1, DAY + 300, "energy_in", 0.2)];
        assert_eq!(spans(&samples, 600)[0].energy_in, 0.0);
    }

    #[test]
    fn the_home_from_the_grid_the_sun_and_the_battery() {
        let measures = vec![measure(1, Role::Grid), measure(2, Role::Solar), measure(3, Role::Battery), consumer(4, "Pompe", None)];
        // Returning 600 W, producing 4 800 W (clamp reversed), charging 1 200 W, pool pump 750 W.
        let power = |id| [(1, -600.0), (2, -4800.0), (3, 1200.0), (4, 750.0)].into_iter().find(|(d, _)| *d == id).map(|(_, p)| p);
        let l = live(&measures, power, |_| None, DAY);
        assert_eq!(l.flows, Flows { grid: Some(-600.0), solar: Some(4800.0), battery: Some(1200.0), home: Some(3000.0) });
        assert_eq!(l.consumers[0].power, 750.0);
        assert_eq!(l.other, Some(2250.0));

        // Without a grid meter, the home is what its measures use; no "other".
        let only = vec![consumer(4, "Pompe", None), consumer(5, "Salon", Some(1)), consumer(6, "Salon 2", Some(1))];
        let l = live(&only, |id| Some(id as f64 * 100.0), |_| None, DAY);
        assert_eq!(l.flows.home, Some(1500.0));
        assert_eq!(l.flows.grid, None);
        assert_eq!(l.other, None);
        assert_eq!(l.consumers.len(), 2, "the two measures of the room add up");
        assert_eq!((l.consumers[0].consumer.name.as_str(), l.consumers[0].power), ("Salon", 1100.0));
    }

    #[test]
    fn a_power_measured_long_ago_is_shown_with_its_time_and_not_taken_from_the_home() {
        let measures = vec![measure(1, Role::Grid), consumer(2, "Chauffe-eau", None), consumer(3, "Frigo", None)];
        // The water heater told 1 332 W of an hour ago; the home uses 456 W now.
        let power = |id| [(1, 456.0), (2, 1332.0), (3, 100.0)].into_iter().find(|(d, _)| *d == id).map(|(_, p)| p);
        let at = |id| (id == 2).then_some(DAY - 3600);
        let l = live(&measures, power, at, DAY);
        assert_eq!((l.consumers[0].power, l.consumers[0].measured_at), (1332.0, Some(DAY - 3600)));
        assert_eq!(l.consumers[1].measured_at, None);
        assert_eq!(l.other, Some(356.0), "only the fridge is taken from the home");
        // Measured a minute ago: that is now.
        let l = live(&measures, power, |id| (id == 2).then_some(DAY - 60), DAY);
        assert_eq!((l.consumers[0].measured_at, l.other), (None, Some(0.0)));
    }

    #[test]
    fn days_add_up_per_role() {
        let measures = vec![measure(1, Role::Grid), measure(2, Role::Solar), consumer(3, "Borne", None)];
        let span = |device_id, start: i64, energy_in, energy_out| Span { device_id, start, end: start + 300, power: 0.0, energy_in, energy_out };
        let spans = vec![
            span(1, DAY + 3600, 2.0, 0.0),
            span(1, DAY + 43_200, 0.0, 1.5),
            span(2, DAY + 43_200, 0.0, 6.0),
            span(3, DAY + 43_200, 1.0, 0.0),
            // The next local day (23:58 UTC on the 9th is 00:58 on the 10th in Paris).
            span(1, DAY + 86_400 + 3480, 0.4, 0.0),
        ];
        let days = daily(&measures, &spans, chrono_tz::Europe::Paris, &["2026-11-09".into(), "2026-11-10".into(), "2026-11-11".into()]);
        let d = &days[0];
        assert_eq!((d.imported, d.exported, d.production), (Some(2.0), Some(1.5), Some(6.0)));
        assert_eq!(d.consumption, Some(6.5), "2 imported − 1.5 exported + 6 produced");
        assert_eq!(d.self_consumed, Some(4.5));
        assert_eq!((d.consumers[0].energy, d.other), (1.0, Some(5.5)));
        assert_eq!((d.charged, d.discharged), (None, None), "no battery");
        assert_eq!(days[1].imported, Some(0.4));
        assert_eq!(days[2].consumption, Some(0.0), "a day without readings");
    }

    #[test]
    fn a_consumption_is_named_by_its_label_first() {
        let plug = |id: i64, label: Option<&str>, room_id: Option<i64>| DeviceView {
            id,
            kind: "switch.relay".into(),
            traits: vec!["switch.relay@1".into(), "energy.power@1".into()],
            source: "shelly".into(),
            source_id: Some(1),
            installation_id: None,
            node_id: None,
            reference: serde_json::json!("plug"),
            name: "Shelly Plug S".into(),
            room_id: None,
            role: Some("consumption".into()),
            measures: crate::devices::Measures { device_id: None, room_id, label: label.map(Into::into) },
            position: 0,
            available: true,
            state: serde_json::Value::Null,
            can_control: true,
            usage: None,
            keep_on: false,
            apart: false,
            auto_off: None,
            favorite: false,
        };
        let rooms = HashMap::from([(7, "Buanderie".to_string())]);
        let m = measures(&[plug(1, Some("Lave-linge"), Some(7)), plug(2, None, Some(7)), plug(3, None, None)], &rooms);
        let names: Vec<&str> = m.iter().map(|m| m.consumer.as_ref().unwrap().name.as_str()).collect();
        assert_eq!(names, ["Lave-linge", "Buanderie", "Shelly Plug S"]);
    }

    #[test]
    fn the_curve_of_a_day() {
        let measures = vec![measure(1, Role::Grid)];
        let spans = vec![
            Span { device_id: 1, start: DAY, end: DAY + 300, power: 1000.0, energy_in: 0.0, energy_out: 0.0 },
            Span { device_id: 1, start: DAY + 300, end: DAY + 600, power: 2000.0, energy_in: 0.0, energy_out: 0.0 },
        ];
        let c = curve(&measures, &spans, DAY, 900, 2);
        assert_eq!(c[0].flows.grid, Some(1500.0));
        assert_eq!(c[0].flows.home, Some(1500.0));
        assert_eq!(c[1].flows.grid, None);
    }

    #[test]
    fn the_lines_of_a_day() {
        let measures = vec![measure(1, Role::Grid), consumer(2, "Borne", None), consumer(3, "Cuisine", Some(7)), consumer(4, "Cuisine", Some(7)), consumer(5, "Chauffe-eau", None)];
        let span = |device_id, start, power| Span { device_id, start, end: start + 900, power, energy_in: 0.0, energy_out: 0.0 };
        let spans = vec![
            span(1, DAY, 3000.0),
            span(2, DAY, 2000.0),
            span(3, DAY, 300.0),
            span(4, DAY, -200.0),
            span(1, DAY + 900, 400.0),
            span(2, DAY + 900, 0.0),
            span(3, DAY + 900, 300.0),
            span(4, DAY + 900, 200.0),
        ];
        let l = lines(&measures, &spans, DAY, 900, 3);
        let names: Vec<&str> = l.consumers.iter().map(|c| c.consumer.name.as_str()).collect();
        assert_eq!(names, ["Borne", "Cuisine", "Chauffe-eau"], "the most used first, a room once");
        assert_eq!(l.consumers[0].power, [Some(2000.0), Some(0.0), None]);
        assert_eq!(l.consumers[1].power, [Some(500.0), Some(500.0), None], "sizes added up");
        assert_eq!(l.consumers[2].power, [None, None, None], "no reading");
        assert_eq!(l.other, [Some(500.0), Some(0.0), None], "never below zero, nothing without the grid");
        assert_eq!(lines(&[measure(1, Role::Grid)], &spans, DAY, 900, 3), Lines::default(), "no consumer: no lines");
    }
}
