//! What Enedis measured on the Linky meter, without any hardware (roadmap E33): the module `linky`
//! reads it through Conso API (`energy.history@1`, its account: a personal token and the meter
//! number, PRM); the core keeps the days and the half hours, and shows them.
//!
//! The days arrive the day after, published by Enedis in the morning; the half hours too, once
//! their collection is on at Enedis. A file exported from the Enedis customer area adds what Conso
//! API does not give (more than a year, the half hours of the past).

use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use chrono::{DateTime, Days, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use chrono_tz::Tz;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Duration;

pub const KIND: &str = "linky";

/// The meter of the linked account, if any.
pub(crate) async fn prm(state: &AppState) -> ApiResult<Option<String>> {
    Ok(db::account(&state.db, KIND).await?.and_then(|a| serde_json::from_str::<Value>(&a.config).ok()?["prm"].as_str().map(str::to_string)))
}

/// What Linky stands for on the energy page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Usage {
    /// The whole home at the meter: the energy page comes from it (no local grid measure).
    Grid,
    /// It fills the days the local grid measure has nothing.
    GridBackup,
    /// Only its own block of the overview.
    None,
}

impl Usage {
    fn parse(s: &str) -> Option<Usage> {
        match s {
            "grid" => Some(Usage::Grid),
            "grid_backup" => Some(Usage::GridBackup),
            "none" => Some(Usage::None),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Usage::Grid => "grid",
            Usage::GridBackup => "grid_backup",
            Usage::None => "none",
        }
    }
}

/// What Linky stands for: as chosen, else what fits (filling the gaps of a local grid measure, or
/// the grid itself without one). `None` without a linked, enabled account.
pub async fn usage(state: &AppState) -> ApiResult<Usage> {
    let Some(account) = db::account(&state.db, KIND).await?.filter(|a| a.enabled && a.secret.is_some()) else { return Ok(Usage::None) };
    let config: Value = serde_json::from_str(&account.config).unwrap_or_default();
    if let Some(u) = config["role"].as_str().and_then(Usage::parse) {
        // Chosen as the grid while a local grid measure exists since: it fills the gaps.
        if u == Usage::Grid && db::has_grid_measure(&state.db).await? {
            return Ok(Usage::GridBackup);
        }
        return Ok(u);
    }
    Ok(if db::has_grid_measure(&state.db).await? { Usage::GridBackup } else { Usage::Grid })
}

/// Chooses what Linky stands for. As the grid, the local grid measures fill its gaps instead.
pub async fn set_usage(state: &AppState, usage: Usage) -> ApiResult<()> {
    let Some(account) = db::account(&state.db, KIND).await? else {
        return Err(ApiError::bad_request(crate::text!("connectez d'abord le compte Linky", "connect the Linky account first", "conecta primero la cuenta Linky")));
    };
    let mut config: Value = serde_json::from_str(&account.config).unwrap_or_else(|_| json!({}));
    config["role"] = json!(usage.as_str());
    db::set_account_config(&state.db, KIND, &config.to_string()).await?;
    if usage == Usage::Grid {
        sqlx::query("UPDATE devices SET role = 'grid_backup' WHERE role = 'grid'").execute(&state.db).await?;
    }
    Ok(())
}

/// A local measure became the grid: Linky, if it was, fills its gaps now.
pub async fn demote(state: &AppState) -> ApiResult<()> {
    let Some(account) = db::account(&state.db, KIND).await? else { return Ok(()) };
    let mut config: Value = serde_json::from_str(&account.config).unwrap_or_else(|_| json!({}));
    if config["role"] == "grid" {
        config["role"] = json!("grid_backup");
        db::set_account_config(&state.db, KIND, &config.to_string()).await?;
    }
    Ok(())
}

/// Reads the last days again (Enedis publishes them the next morning, sometimes later).
pub async fn refresh(state: &AppState) -> ApiResult<Option<usize>> {
    refresh_from(state, 10).await
}

/// What the module gave: the days (Wh) and the half hours of the last week (W).
struct Read {
    prm: String,
    days: Vec<(String, Option<f64>, Option<f64>)>,
    curves: Vec<Vec<(i64, f64)>>,
}

/// Asks the module that gives `energy.history@1` for the days of the last `back` days and the
/// half hours of the last week (`None`: its account is not connected).
async fn read(state: &AppState, back: u64) -> ApiResult<Option<Read>> {
    let Some(prm) = prm(state).await? else { return Ok(None) };
    let today = crate::rollup::local_day(db::now(), state.cfg.timezone);
    let asked = json!({"from": (today - Days::new(back)).to_string(), "until": (today - Days::new(1)).to_string()});
    let list = match crate::modules::ask_service(&state.db, "energy.history@1", "days", &asked).await {
        None => return Ok(None),
        Some(Err(e)) => return Err(ApiError::bad_gateway(e)),
        Some(Ok(list)) => list,
    };
    let wh = |v: &Value| v.as_f64().map(|kwh| kwh * 1000.0);
    let days = list.as_array().into_iter().flatten().filter_map(|d| Some((d["day"].as_str()?.to_string(), wh(&d["consumption"]), wh(&d["production"])))).collect();
    let mut curves = vec![];
    for back in 1..=7 {
        let asked = json!({"day": (today - Days::new(back)).to_string()});
        if let Some(Ok(curve)) = crate::modules::ask_service(&state.db, "energy.history@1", "curve", &asked).await {
            curves.push(curve.as_array().into_iter().flatten().filter_map(|p| Some((p["ts"].as_i64()?, p["power"].as_f64()?))).collect());
        }
    }
    Ok(Some(Read { prm, days, curves }))
}

async fn keep(state: &AppState, read: &Read) -> ApiResult<usize> {
    for (day, consumption, production) in &read.days {
        db::set_linky_day(&state.db, &read.prm, day, *consumption, *production).await?;
    }
    db::set_linky_curve(&state.db, &read.prm, &read.curves.concat()).await?;
    Ok(read.days.len())
}

/// Reads the days of the last `back` days again (a year once connected): how many came.
pub async fn refresh_from(state: &AppState, back: u64) -> ApiResult<Option<usize>> {
    match read(state, back).await? {
        Some(read) => Ok(Some(keep(state, &read).await?)),
        None => Ok(None),
    }
}

/// Forgets what was kept of the meter and reads its year again. What was kept stays if Enedis
/// does not answer: it is forgotten only once the new year is there.
pub async fn read_again(state: &AppState) -> ApiResult<Option<usize>> {
    let Some(read) = read(state, 365).await? else { return Ok(None) };
    db::clear_linky(&state.db, &read.prm).await?;
    Ok(Some(keep(state, &read).await?))
}

/// The times of the day Enedis is read: when it has published the day before (from 6 o'clock,
/// sometimes until 10), and once more in the afternoon. After the first, only if the day before
/// is still missing.
const SLOTS: [(u32, u32); 3] = [(6, 30), (9, 45), (14, 0)];

/// The next time to read Enedis after `now`, and whether it is the first of its day.
fn next_slot(now: i64, tz: Tz) -> (i64, bool) {
    let today = crate::rollup::local_day(now, tz);
    let at = |day: NaiveDate, (h, m): (u32, u32)| tz.from_local_datetime(&day.and_time(NaiveTime::from_hms_opt(h, m, 0).unwrap_or_default())).earliest().map(|t| t.timestamp());
    for day in [today, today + Days::new(1)] {
        for (i, slot) in SLOTS.iter().enumerate() {
            if let Some(ts) = at(day, *slot).filter(|ts| *ts > now) {
                return (ts, i == 0);
            }
        }
    }
    (now + 6 * 3600, true)
}

/// Whether Enedis already gave the day before.
async fn has_yesterday(state: &AppState) -> ApiResult<bool> {
    let Some(prm) = prm(state).await? else { return Ok(true) };
    let yesterday = (crate::rollup::local_day(db::now(), state.cfg.timezone) - Days::new(1)).to_string();
    Ok(db::linky_days(&state.db, &prm, &yesterday, &yesterday).await?.iter().any(|(_, c, _)| c.is_some()))
}

/// At start, then each morning once Enedis has published (again later if it was late).
pub async fn run_loop(state: AppState) {
    let mut first = true;
    loop {
        if first || !has_yesterday(&state).await.unwrap_or(false) {
            if let Err(e) = refresh(&state).await {
                tracing::warn!("Linky not read: {}", e.message.en);
            }
        }
        let now = db::now();
        let (at, morning) = next_slot(now, state.cfg.timezone);
        tokio::time::sleep(Duration::from_secs((at - now).max(60) as u64)).await;
        first = morning;
    }
}

/// What an Enedis file brought.
#[derive(Debug, Serialize, PartialEq)]
pub struct Imported {
    /// Half hours kept.
    pub half_hours: usize,
    /// Days whose energy was not known yet.
    pub days: usize,
    pub from: Option<String>,
    pub until: Option<String>,
}

/// What a column of the file holds.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Unit {
    Kw,
    W,
    Wh,
    Kwh,
}

/// A header name without case, accents, spaces or units around it ("Début" → "debut"; a
/// Latin-1 « é » read as UTF-8 is lost: "dbut").
fn plain(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'É' | 'È' => 'e',
            c => c,
        })
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase()
}

/// A time of the file: with its offset, or in local time.
fn time(s: &str, tz: Tz) -> Option<i64> {
    let s = s.trim();
    if let Ok(t) = DateTime::parse_from_rfc3339(s) {
        return Some(t.timestamp());
    }
    let naive = ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M", "%d/%m/%Y %H:%M:%S", "%d/%m/%Y %H:%M"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(s, f).ok())
        .or_else(|| ["%Y-%m-%d", "%d/%m/%Y"].iter().find_map(|f| NaiveDate::parse_from_str(s, f).ok()).map(|d| d.and_time(NaiveTime::MIN)))?;
    tz.from_local_datetime(&naive).earliest().map(|t| t.timestamp())
}

/// The mean power of each half hour (W, by its start) and the energy of each day (Wh).
type Parsed = (BTreeMap<i64, f64>, BTreeMap<NaiveDate, f64>);

/// What a file exported from the Enedis customer area holds: the half hours (W) and the days
/// (Wh). Separated by « ; », with a header naming the time (`debut`: start of the interval,
/// `fin`, `horodate` or `date`: its end) and the value (`kW`, `W`, `Wh`, `kWh`, or `valeur`: W
/// for a curve, Wh for days); lines before the header are left aside.
fn parse(text: &str, tz: Tz) -> Result<Parsed, ApiError> {
    let unreadable = || {
        ApiError::bad_request(crate::text!(
            "fichier non reconnu : il faut un export CSV de l'espace client Enedis (une colonne de date, une de valeur)",
            "file not recognised: a CSV export of the Enedis customer area is needed (a date column, a value column)",
            "archivo no reconocido: se necesita una exportación CSV del área de cliente de Enedis (una columna de fecha y una de valor)",
        ))
    };
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let cells = |l: &str| l.split(';').map(|c| c.trim().trim_matches('"').to_string()).collect::<Vec<_>>();
    // (time column, it is the start, value column, its unit)
    let mut header = None;
    for line in lines.by_ref() {
        let names: Vec<String> = cells(line).iter().map(|c| plain(c)).collect();
        let when = names.iter().enumerate().find_map(|(i, n)| match n.as_str() {
            "debut" | "dbut" | "datedebut" | "datededebut" | "dbutdelapriode" | "debutdelaperiode" => Some((i, true)),
            "fin" | "horodate" | "date" | "datefin" | "datedefin" | "datedelamesure" => Some((i, false)),
            _ => None,
        });
        let value = names.iter().enumerate().find_map(|(i, n)| match n.as_str() {
            "kw" | "valeurkw" | "puissancekw" => Some((i, Some(Unit::Kw))),
            "w" | "valeurw" | "puissancew" => Some((i, Some(Unit::W))),
            "wh" | "valeurwh" | "energiewh" | "consommationwh" => Some((i, Some(Unit::Wh))),
            "kwh" | "valeurkwh" | "energiekwh" | "consommationkwh" => Some((i, Some(Unit::Kwh))),
            "valeur" | "consommation" => Some((i, None)),
            _ => None,
        });
        if let (Some((t, start)), Some((v, unit))) = (when, value) {
            header = Some((t, start, v, unit));
            break;
        }
    }
    let (t, start, v, unit) = header.ok_or_else(unreadable)?;
    let mut points: Vec<(i64, f64)> = lines
        .filter_map(|l| {
            let c = cells(l);
            let value = c.get(v)?.replace(',', ".").parse::<f64>().ok()?;
            Some((time(c.get(t)?, tz)?, value))
        })
        .collect();
    points.sort_by_key(|p| p.0);
    points.dedup_by_key(|p| p.0);
    if points.len() < 2 {
        return Err(unreadable());
    }
    // The step of the file: the most frequent gap between two lines.
    let mut gaps: BTreeMap<i64, usize> = BTreeMap::new();
    for w in points.windows(2) {
        *gaps.entry(w[1].0 - w[0].0).or_default() += 1;
    }
    let step = gaps.into_iter().max_by_key(|(_, n)| *n).map(|(g, _)| g).unwrap_or(1800);
    let mut half_hours = BTreeMap::new();
    let mut days = BTreeMap::new();
    if step >= 23 * 3600 {
        // A value a day: its energy.
        let wh = match unit {
            Some(Unit::Kwh) => 1000.0,
            Some(Unit::Wh) | None => 1.0,
            _ => return Err(unreadable()),
        };
        // A date names the day it measures, whatever its column.
        for (ts, value) in points {
            days.insert(crate::rollup::local_day(ts, tz), value * wh);
        }
        return Ok((half_hours, days));
    }
    if !(1..=3600).contains(&step) || 1800 % step != 0 && step != 3600 {
        return Err(ApiError::bad_request(crate::text!(
            "pas de temps du fichier non pris en charge : il faut des demi-heures, des heures ou des jours",
            "time step of the file not supported: half hours, hours or days are needed",
            "paso de tiempo del archivo no admitido: se necesitan medias horas, horas o días",
        )));
    }
    // The mean power of each half hour, from the values of its steps.
    let mut sums: BTreeMap<i64, (f64, usize)> = BTreeMap::new();
    for (ts, value) in points {
        let from = if start { ts } else { ts - step };
        let watts = match unit {
            Some(Unit::Kw) => value * 1000.0,
            Some(Unit::W) | None => value,
            Some(Unit::Wh) => value * 3600.0 / step as f64,
            Some(Unit::Kwh) => value * 1000.0 * 3600.0 / step as f64,
        };
        let firsts = if step == 3600 { vec![from, from + 1800] } else { vec![from - from.rem_euclid(1800)] };
        for half in firsts {
            let s = sums.entry(half).or_default();
            s.0 += watts;
            s.1 += 1;
        }
    }
    let per_half = (1800 / step.min(1800)) as usize;
    for (half, (sum, n)) in sums {
        // A half hour told only in part is left aside.
        if n >= per_half {
            half_hours.insert(half, sum / n as f64);
        }
    }
    // The energy of each whole local day.
    let midnight = |d: NaiveDate| tz.from_local_datetime(&d.and_time(NaiveTime::MIN)).earliest().map_or(0, |t| t.timestamp());
    let (Some(first), Some(last)) = (half_hours.keys().next().copied(), half_hours.keys().last().copied()) else {
        return Ok((half_hours, days));
    };
    let mut day = crate::rollup::local_day(first, tz);
    while day <= crate::rollup::local_day(last, tz) {
        let (from, until) = (midnight(day), midnight(day + Days::new(1)));
        let part: Vec<f64> = half_hours.range(from..until).map(|(_, w)| *w).collect();
        if part.len() as i64 == (until - from) / 1800 {
            days.insert(day, part.iter().sum::<f64>() / 2.0);
        }
        day = day + Days::new(1);
    }
    Ok((half_hours, days))
}

/// Keeps what a file exported from the Enedis customer area holds: its half hours, and the
/// energy of the days not known yet (what Enedis gave through Conso API stays).
pub async fn import(state: &AppState, name: &str, body: &[u8]) -> ApiResult<Imported> {
    let Some(prm) = prm(state).await? else {
        return Err(ApiError::bad_request(crate::text!("connectez d'abord le compte Linky", "connect the Linky account first", "conecta primero la cuenta Linky")));
    };
    let lower = name.to_ascii_lowercase();
    if lower.contains("prod") || lower.contains("inject") {
        return Err(ApiError::bad_request(crate::text!(
            "seule la consommation se lit d'un fichier ; la production vient de Conso API",
            "only the consumption is read from a file; the production comes from Conso API",
            "solo el consumo se lee de un archivo; la producción viene de Conso API",
        )));
    }
    // The meter of the file, when its name tells it (`…_12345678901234_…`).
    let digits: Vec<&str> = name.split(|c: char| !c.is_ascii_digit()).filter(|d| d.len() == 14).collect();
    if !digits.is_empty() && !digits.contains(&prm.as_str()) {
        return Err(ApiError::bad_request(crate::text!("ce fichier est celui d'un autre compteur", "this file is that of another meter", "este archivo es de otro contador")));
    }
    let text = String::from_utf8(body.to_vec()).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect());
    let (half_hours, days) = parse(&text, state.cfg.timezone)?;
    let points: Vec<(i64, f64)> = half_hours.iter().map(|(t, w)| (*t, *w)).collect();
    db::set_linky_curve(&state.db, &prm, &points).await?;
    let mut added = 0;
    for (day, wh) in &days {
        if db::fill_linky_day(&state.db, &prm, &day.to_string(), *wh).await? {
            added += 1;
        }
    }
    let tz = state.cfg.timezone;
    let span = |ts: Option<&i64>| ts.map(|t| crate::rollup::local_day(*t, tz));
    let from = span(half_hours.keys().next()).into_iter().chain(days.keys().next().copied()).min();
    let until = span(half_hours.keys().last()).into_iter().chain(days.keys().last().copied()).max();
    Ok(Imported { half_hours: half_hours.len(), days: added, from: from.map(|d| d.to_string()), until: until.map(|d| d.to_string()) })
}

/// A day as Enedis measured it, and what the modules measured that day.
#[derive(Debug, Serialize)]
pub struct LinkyDay {
    pub day: String,
    /// kWh drawn from the grid, as the meter counted them.
    pub consumption: Option<f64>,
    /// kWh returned to the grid.
    pub production: Option<f64>,
    /// What it cost at the tariff: each half hour at its price when the curve is known.
    pub cost: Option<f64>,
    /// The cost comes from the day's total at one price (no half hours for that day).
    pub estimated: bool,
    /// kWh drawn from the grid as the modules of Breezone measured them (a grid meter), if kept.
    pub measured: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct LinkyView {
    pub prm: Option<String>,
    pub days: Vec<LinkyDay>,
    /// What Linky stands for on the energy page.
    pub role: Usage,
}

/// The `n` last days, today included as on the energy page (oldest first), with their cost at the
/// tariff of `installation_id`. Enedis gives a day the next one: today is never among them.
pub async fn view(state: &AppState, n: u64, installation_id: Option<i64>) -> ApiResult<LinkyView> {
    let Some(prm) = prm(state).await? else {
        return Ok(LinkyView { prm: None, days: vec![], role: Usage::None });
    };
    let tz = state.cfg.timezone;
    let today = crate::rollup::local_day(db::now(), tz);
    let first = today - Days::new(n.clamp(1, 5 * 365 + 1) - 1);
    let label = |d: NaiveDate| d.format("%Y-%m-%d").to_string();
    let rows = db::linky_days(&state.db, &prm, &label(first), &label(today)).await?;
    let tariffs = crate::api::price::tariffs(state, installation_id).await?;
    let known = crate::api::price::colors(state, first - Days::new(1), today).await?;
    let color = |d: NaiveDate| known.get(&d).copied();
    let measured: std::collections::HashMap<String, f64> = sqlx::query_as::<_, (String, String)>("SELECT day, data FROM energy_days WHERE day >= ? AND day <= ?")
        .bind(label(first))
        .bind(label(today))
        .fetch_all(&state.db)
        .await?
        .into_iter()
        .filter_map(|(day, data)| Some((day, serde_json::from_str::<Value>(&data).ok()?["imported"].as_f64()?)))
        .collect();
    let mut days = vec![];
    for (day, consumption, production) in rows {
        let Ok(date) = NaiveDate::parse_from_str(&day, "%Y-%m-%d") else { continue };
        let midnight = |d: NaiveDate| tz.from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap_or_default()).earliest().map_or(0, |t| t.timestamp());
        let curve = db::linky_curve(&state.db, &prm, midnight(date), midnight(date + Days::new(1))).await?;
        let (cost, estimated) = if curve.len() >= 40 {
            let points: Vec<crate::energy::CurvePoint> =
                curve.iter().map(|(ts, w)| crate::energy::CurvePoint { ts: *ts, flows: crate::energy::Flows { grid: Some(*w), ..Default::default() } }).collect();
            (crate::price::day_cost(&tariffs, &color, tz, date, &points, 1800).map(|c| c.energy + c.subscription), false)
        } else {
            // The whole day at the price of its middle: an estimate, said so.
            let at = crate::price::price_at(&tariffs, &color, tz, midnight(date) + 12 * 3600);
            let sub = crate::price::day_cost(&tariffs, &color, tz, date, &[], 1800).map(|c| c.subscription);
            (at.zip(consumption).map(|(p, wh)| wh / 1000.0 * p.price + sub.unwrap_or(0.0)), true)
        };
        let kwh = |wh: Option<f64>| wh.map(|v| (v / 10.0).round() / 100.0);
        days.push(LinkyDay {
            consumption: kwh(consumption),
            production: kwh(production),
            cost: cost.map(|c| (c * 100.0).round() / 100.0),
            estimated,
            measured: measured.get(&day).map(|v| (v * 100.0).round() / 100.0),
            day,
        });
    }
    Ok(LinkyView { prm: Some(prm), days, role: usage(state).await? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Europe::Paris;

    fn at(s: &str) -> i64 {
        Paris.from_local_datetime(&NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()).earliest().unwrap().timestamp()
    }

    #[test]
    fn read_each_morning_then_again_if_late() {
        assert_eq!(next_slot(at("2026-12-02 03:00"), Paris), (at("2026-12-02 06:30"), true));
        assert_eq!(next_slot(at("2026-12-02 06:30"), Paris), (at("2026-12-02 09:45"), false));
        assert_eq!(next_slot(at("2026-12-02 12:00"), Paris), (at("2026-12-02 14:00"), false));
        assert_eq!(next_slot(at("2026-12-02 20:00"), Paris), (at("2026-12-03 06:30"), true));
    }

    #[test]
    fn half_hours_in_kw_from_their_start() {
        let mut csv = String::from("\u{feff}Identifiant PRM;12345678901234\n\ndebut;kW\n");
        for i in 0..48 {
            let t = NaiveDate::from_ymd_opt(2025, 1, 15).unwrap().and_hms_opt(0, 0, 0).unwrap() + chrono::Duration::minutes(30 * i);
            csv.push_str(&format!("{};0,5\n", t.format("%Y-%m-%dT%H:%M:%S+01:00")));
        }
        let (halves, days) = parse(&csv, Paris).unwrap();
        assert_eq!(halves.len(), 48);
        assert_eq!(halves[&at("2025-01-15 00:00")], 500.0);
        assert_eq!(days[&NaiveDate::from_ymd_opt(2025, 1, 15).unwrap()], 12000.0, "500 W for a day");
    }

    #[test]
    fn hours_in_wh_from_their_end_and_a_partial_day() {
        let csv = "Horodate;Valeur (Wh)\n15/01/2025 01:00:00;400\n15/01/2025 02:00:00;600\n15/01/2025 03:00:00;\n";
        let (halves, days) = parse(csv, Paris).unwrap();
        assert_eq!((halves[&at("2025-01-15 00:00")], halves[&at("2025-01-15 00:30")], halves[&at("2025-01-15 01:30")]), (400.0, 400.0, 600.0));
        assert!(days.is_empty(), "a day told only in part has no energy");
    }

    #[test]
    fn days_in_wh() {
        let csv = "Date de la mesure;Consommation (Wh)\n2025-01-15;8450\n2025-01-16;9100\n";
        let (halves, days) = parse(csv, Paris).unwrap();
        assert!(halves.is_empty());
        assert_eq!(days.into_iter().collect::<Vec<_>>(), [(NaiveDate::from_ymd_opt(2025, 1, 15).unwrap(), 8450.0), (NaiveDate::from_ymd_opt(2025, 1, 16).unwrap(), 9100.0)]);
    }

    #[test]
    fn latin1_header_and_unknown_files() {
        let latin1: Vec<u8> = b"D\xe9but;kW\n2025-01-15 00:00:00;1\n2025-01-15 00:30:00;2\n".to_vec();
        let text: String = latin1.iter().map(|b| *b as char).collect();
        assert_eq!(parse(&text, Paris).unwrap().0.len(), 2);
        assert!(parse("a;b\n1;2\n", Paris).is_err());
        assert!(parse("debut;kW\n2025-01-15 00:00:00;1\n2025-01-15 00:20:00;1\n", Paris).is_err(), "a step of 20 min is not a part of the half hour");
    }
}
