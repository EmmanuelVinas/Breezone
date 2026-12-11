//! The offers of the electricity suppliers, from the modules (service contract `tariff.offers@1`,
//! roadmap E32): each module gives its offers, then the prices of the one a contract is on.
//!
//! An offer of fixed grids (a regulated tariff) answers `tariffs`: one grid per date it changed,
//! read again every week; they replace the tariffs of the installation. An offer whose prices
//! change every day (a market of the day ahead) answers `prices`: the price of each stretch, from
//! which a tariff is made for each local day, read again every hour; the days before are kept.
//!
//! What the module does not give is kept from the tariffs there were: the price the surplus is
//! bought at, the subscription of an offer of daily prices that has none.

use crate::db;
use crate::modules::manifest::Manifest;
use crate::price::{Calendar, ColorProfiles, Contract, DayProfile, PriceSlot, Tariff};
use crate::traits::{Field, Label};
use crate::AppState;
use anyhow::{anyhow, bail};
use chrono::{DateTime, Days, NaiveDate, NaiveTime, TimeZone};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};
use std::time::Duration;

pub const CONTRACT: &str = "tariff.offers@1";

/// An offer of a module.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    /// The module that gives it (filled by Breezone).
    #[serde(default)]
    pub module: String,
    pub id: String,
    pub name: Label,
    pub supplier: String,
    /// ISO 3166-1 alpha-2.
    pub countries: Vec<String>,
    /// Prices that change every day (else fixed grids).
    pub dynamic: bool,
    /// The prices depend on the subscribed power.
    #[serde(default)]
    pub power: bool,
    /// The off-peak hours are those of the home (set with the contract).
    #[serde(default)]
    pub offpeak: bool,
    /// What else the contract sets for it (a region, a markup…).
    #[serde(default)]
    pub params: Vec<Field>,
}

/// How long the offers of a module are kept before it is asked again.
const KEPT: i64 = 6 * 3600;

/// The offers of a module, and when it was asked.
type Kept = (i64, Vec<Offer>);

static OFFERS: LazyLock<RwLock<HashMap<String, Kept>>> = LazyLock::new(Default::default);

/// The offers of a module (asked again after a while; none when it cannot be asked).
async fn of_module(db: &db::Db, m: &Manifest) -> Vec<Offer> {
    let now = db::now();
    if let Some((at, list)) = OFFERS.read().unwrap_or_else(|e| e.into_inner()).get(&m.id) {
        if now - at < KEPT {
            return list.clone();
        }
    }
    let list: Vec<Offer> = match crate::modules::ask(db, m, CONTRACT, "offers", &json!({})).await {
        Some(Ok(v)) => serde_json::from_value::<Vec<Offer>>(v)
            .map_err(|e| crate::modules::log(&m.id, "warn", format!("{CONTRACT} offers: {e}")))
            .unwrap_or_default()
            .into_iter()
            .map(|o| Offer { module: m.id.clone(), ..o })
            .collect(),
        _ => return vec![],
    };
    OFFERS.write().unwrap_or_else(|e| e.into_inner()).insert(m.id.clone(), (now, list.clone()));
    list
}

/// The offers of every module that gives some.
pub async fn list(db: &db::Db) -> Vec<Offer> {
    let mut out = vec![];
    for m in crate::modules::service_providers(CONTRACT) {
        out.extend(of_module(db, m).await);
    }
    out
}

/// The offer a contract is on (`None`: prices of one's own). One kept before the modules gave the
/// offers names none: the first module that has an offer of that id.
pub async fn offer_of(db: &db::Db, c: &Contract) -> Option<Offer> {
    if c.offer == "custom" {
        return None;
    }
    list(db).await.into_iter().find(|o| o.id == c.offer && c.module.as_deref().is_none_or(|m| m == o.module))
}

/// The tariff stored last (what the module does not give is kept from it).
async fn previous(db: &db::Db, installation_id: i64) -> Option<Tariff> {
    db::tariffs(db, installation_id).await.ok()?.last().and_then(|(_, json)| serde_json::from_str(json).ok())
}

/// A price of a stretch, as a module gives it.
#[derive(Debug, Clone, Deserialize)]
pub struct Stretch {
    pub start: String,
    pub end: String,
    pub price: f64,
    #[serde(default)]
    pub name: Option<String>,
}

/// The tariff of each local day from `from` to `until` (both included) made of the prices of the
/// stretches: a profile of the day, its slots by local time. A day the stretches do not cover from
/// its midnight is left out (its prices are not published yet); an hour that comes twice (the
/// clocks go back) keeps its first prices.
pub fn days(stretches: &[Stretch], tz: Tz, from: NaiveDate, until: NaiveDate, name: &str, subscription: f64, export_price: Option<f64>) -> Vec<(NaiveDate, Tariff)> {
    let parsed: Vec<(i64, i64, f64, String)> = stretches
        .iter()
        .filter_map(|s| {
            let start = DateTime::parse_from_rfc3339(&s.start).ok()?.timestamp();
            let end = DateTime::parse_from_rfc3339(&s.end).ok()?.timestamp();
            (end > start && s.price.is_finite()).then(|| (start, end, s.price, s.name.clone().unwrap_or_default()))
        })
        .collect();
    let midnight = |d: NaiveDate| tz.from_local_datetime(&d.and_time(NaiveTime::MIN)).earliest().map(|t| t.timestamp());
    let mut out = vec![];
    let mut day = from;
    while day <= until {
        let (Some(start), Some(end)) = (midnight(day), day.succ_opt().and_then(midnight)) else { break };
        let mut within: Vec<&(i64, i64, f64, String)> = parsed.iter().filter(|(s, e, ..)| *s < end && *e > start).collect();
        within.sort_by_key(|(s, ..)| *s);
        let mut slots: Vec<PriceSlot> = vec![];
        let mut last: Option<NaiveTime> = None;
        let mut covered = start;
        for (s, e, price, slot_name) in within {
            if *s > covered {
                // A hole: the prices after it are not known for sure.
                break;
            }
            let at = (*s).max(start);
            let clock = DateTime::from_timestamp(at, 0).unwrap_or_default().with_timezone(&tz).time();
            covered = covered.max(*e);
            if last.is_some_and(|l| clock <= l) {
                continue;
            }
            last = Some(clock);
            if slots.last().is_some_and(|p| p.price == *price && &p.name == slot_name) {
                continue;
            }
            slots.push(PriceSlot { start: clock.format("%H:%M").to_string(), name: slot_name.clone(), price: *price });
        }
        if covered >= end && slots.first().is_some_and(|s| s.start == "00:00") {
            let profile = DayProfile { id: "day".into(), name: name.chars().take(60).collect(), color: None, slots };
            let calendar = Calendar { day_start: "00:00".into(), weekdays: vec!["day".into(); 7], colors: ColorProfiles::default() };
            out.push((day, Tariff { subscription, export_price, profiles: vec![profile], calendar }));
        }
        match day.succ_opt() {
            Some(next) => day = next,
            None => break,
        }
    }
    out
}

/// The grids of an offer of fixed grids, as the module gives them: (from, tariff), each checked;
/// the subscription and the buy-back price it lacks taken from `previous`.
pub fn grids(answer: &Value, previous: Option<&Tariff>) -> anyhow::Result<Vec<(NaiveDate, Tariff)>> {
    let mut out = vec![];
    for g in answer.as_array().into_iter().flatten() {
        let from = g["from"].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).ok_or_else(|| anyhow!("a grid without its date"))?;
        let mut t = g["tariff"].clone();
        if let Some(o) = t.as_object_mut() {
            if o.get("subscription").is_none_or(Value::is_null) {
                o.insert("subscription".into(), json!(previous.map_or(0.0, |p| p.subscription)));
            }
            if o.get("export_price").is_none_or(Value::is_null) {
                o.insert("export_price".into(), json!(previous.and_then(|p| p.export_price)));
            }
        }
        let tariff: Tariff = serde_json::from_value(t).map_err(|e| anyhow!("the grid of {from}: {e}"))?;
        crate::price::validate(&tariff).map_err(|e| anyhow!("the grid of {from}: {e}"))?;
        out.push((from, tariff));
    }
    out.sort_by_key(|(d, _)| *d);
    out.dedup_by_key(|(d, _)| *d);
    Ok(out)
}

fn ask_failed(e: Option<Result<Value, String>>, m: &str) -> anyhow::Error {
    match e {
        Some(Err(e)) => anyhow!("{e}"),
        _ => anyhow!("the {m} module cannot be asked (switched off, or its account is not connected)"),
    }
}

/// Reads the prices of the offer of an installation's contract from its module and stores them.
/// Returns how many tariffs were stored (0: an offer of one's own).
pub async fn sync_contract(state: &AppState, installation_id: i64, contract: &Contract) -> anyhow::Result<usize> {
    if contract.offer == "custom" {
        return Ok(0);
    }
    let Some(offer) = offer_of(&state.db, contract).await else {
        bail!("no module gives the offer {} (switched off, or not installed)", contract.offer);
    };
    let m = crate::modules::manifest(&offer.module).ok_or_else(|| anyhow!("unknown module {}", offer.module))?;
    if let Some(f) = offer.params.iter().find(|f| !f.optional && contract.params.get(&f.name).is_none_or(Value::is_null)) {
        bail!("{}: needed by this offer", f.name);
    }
    let before = previous(&state.db, installation_id).await;
    let params = Value::Object(contract.params.clone());
    let rows: Vec<(NaiveDate, Tariff)>;
    let since;
    if offer.dynamic {
        let tz = state.cfg.timezone;
        let today = crate::rollup::local_day(db::now(), tz);
        let (from, until) = (today - Days::new(1), today + Days::new(1));
        let asked = json!({"offer": offer.id, "from": from.to_string(), "until": until.to_string(), "currency": contract.currency, "params": params});
        let answer = crate::modules::ask(&state.db, m, CONTRACT, "prices", &asked).await;
        let Some(Ok(answer)) = answer else { return Err(ask_failed(answer, &m.id)) };
        let stretches: Vec<Stretch> = serde_json::from_value(answer)?;
        let asked = json!({"offer": offer.id, "currency": contract.currency, "params": params});
        let subscription = match crate::modules::ask(&state.db, m, CONTRACT, "subscription", &asked).await {
            Some(Ok(v)) => v["per_month"].as_f64(),
            _ => None,
        };
        let subscription = subscription.or(before.as_ref().map(|t| t.subscription)).unwrap_or(0.0);
        let mut list = days(&stretches, tz, from, until, &offer.name.fr, (subscription * 100.0).round() / 100.0, before.as_ref().and_then(|t| t.export_price));
        list.retain(|(_, t)| crate::price::validate(t).is_ok());
        if list.is_empty() {
            bail!("the {} module gave no prices for {from} to {until}", m.id);
        }
        since = Some(list[0].0.to_string());
        rows = list;
    } else {
        if offer.power && contract.power_kva.is_none() {
            bail!("the subscribed power is needed for the prices of this offer");
        }
        let asked = json!({"offer": offer.id, "power_kva": contract.power_kva, "offpeak": contract.offpeak, "params": params});
        let answer = crate::modules::ask(&state.db, m, CONTRACT, "tariffs", &asked).await;
        let Some(Ok(answer)) = answer else { return Err(ask_failed(answer, &m.id)) };
        rows = grids(&answer, before.as_ref())?;
        if rows.is_empty() {
            bail!("the {} module has no prices for this offer", m.id);
        }
        since = None;
    }
    let stored: Vec<(String, String)> = rows.iter().map(|(from, t)| (from.format("%Y-%m-%d").to_string(), serde_json::to_string(t).unwrap_or_default())).collect();
    db::replace_tariffs(&state.db, installation_id, since.as_deref(), &stored).await?;
    Ok(stored.len())
}

/// When the grids of an installation were last read (a timestamp).
fn synced_key(installation_id: i64) -> String {
    format!("offers.synced_at.{installation_id}")
}

const HOUR: i64 = 3600;
const WEEK: i64 = 7 * 86_400;

/// The prices of each contract on an offer of a module: those that change every day every hour,
/// the grids every week (a restart does not read them again before).
pub async fn run_loop(state: AppState) {
    let mut daily: HashMap<i64, i64> = HashMap::new();
    loop {
        let now = db::now();
        for (id, contract) in db::contracts(&state.db).await.unwrap_or_default() {
            if contract.offer == "custom" {
                continue;
            }
            let Some(offer) = offer_of(&state.db, &contract).await else { continue };
            let due = if offer.dynamic {
                daily.get(&id).is_none_or(|at| now - at >= HOUR)
            } else {
                let last = db::get_setting(&state.db, &synced_key(id)).await.ok().flatten().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
                now - last >= WEEK
            };
            if !due {
                continue;
            }
            match sync_contract(&state, id, &contract).await {
                Ok(n) => tracing::debug!("{} {}: {n} tariffs", offer.module, offer.id),
                Err(e) => tracing::warn!("prices of the {} offer {} not read: {e:#}", offer.module, offer.id),
            }
            // Read or not, tried again at the next turn; saving the contract reads them at once.
            if offer.dynamic {
                daily.insert(id, now);
            } else {
                let _ = db::set_setting(&state.db, &synced_key(id), &now.to_string()).await;
            }
        }
        tokio::time::sleep(Duration::from_secs(15 * 60)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Europe::{London, Paris};

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn stretch(start: &str, end: &str, price: f64) -> Stretch {
        Stretch { start: start.into(), end: end.into(), price, name: None }
    }

    #[test]
    fn a_tariff_for_each_day_of_prices() {
        // Hourly prices in UTC for the local day of 10 December in Paris (UTC+1), the same twice
        // in a row merged; nothing yet for the 11th.
        let mut list = vec![];
        for h in 0..24 {
            let start = Paris.from_local_datetime(&d("2026-12-10").and_hms_opt(h, 0, 0).unwrap()).unwrap().to_utc();
            let price = if h < 6 {
                0.10
            } else if h == 18 {
                -0.01
            } else {
                0.20
            };
            list.push(stretch(&start.to_rfc3339(), &(start + chrono::Duration::hours(1)).to_rfc3339(), price));
        }
        let out = days(&list, Paris, d("2026-12-09"), d("2026-12-11"), "Spot", 12.5, Some(0.04));
        assert_eq!(out.len(), 1, "the 9th and the 11th are not covered");
        let (day, t) = &out[0];
        assert_eq!(*day, d("2026-12-10"));
        assert_eq!(crate::price::validate(t), Ok(()));
        assert_eq!((t.subscription, t.export_price), (12.5, Some(0.04)));
        let slots: Vec<(&str, f64)> = t.profiles[0].slots.iter().map(|s| (s.start.as_str(), s.price)).collect();
        assert_eq!(slots, vec![("00:00", 0.10), ("06:00", 0.20), ("18:00", -0.01), ("19:00", 0.20)]);
    }

    #[test]
    fn the_clocks_going_back_keep_the_first_hour() {
        // 25 October 2026 in London: 01:00 to 02:00 comes twice (BST then GMT).
        let mut list = vec![];
        let first = London.from_local_datetime(&d("2026-10-25").and_hms_opt(0, 0, 0).unwrap()).unwrap().to_utc();
        for h in 0..25 {
            let start = first + chrono::Duration::hours(h);
            list.push(stretch(&start.to_rfc3339(), &(start + chrono::Duration::hours(1)).to_rfc3339(), h as f64 / 100.0));
        }
        let out = days(&list, London, d("2026-10-25"), d("2026-10-25"), "Agile", 0.0, None);
        let slots = &out[0].1.profiles[0].slots;
        assert_eq!(slots.len(), 24);
        assert_eq!((slots[1].start.as_str(), slots[1].price), ("01:00", 0.01));
        assert_eq!((slots[2].start.as_str(), slots[2].price), ("02:00", 0.03));
        assert_eq!(crate::price::validate(&out[0].1), Ok(()));
    }

    #[test]
    fn a_long_stretch_covers_the_day() {
        // A flat rate valid for weeks (an offer of one price) gives the day one slot.
        let out = days(
            &[Stretch { start: "2026-12-01T00:00:00Z".into(), end: "2027-01-01T00:00:00Z".into(), price: 0.25, name: Some("Flat".into()) }],
            London,
            d("2026-12-10"),
            d("2026-12-10"),
            "Flex",
            0.0,
            None,
        );
        assert_eq!(out[0].1.profiles[0].slots.len(), 1);
        assert_eq!(out[0].1.profiles[0].slots[0].name, "Flat");
    }

    #[test]
    fn grids_keep_what_the_module_does_not_give() {
        let before = Tariff {
            subscription: 15.0,
            export_price: Some(0.05),
            profiles: vec![DayProfile { id: "normal".into(), name: "x".into(), color: None, slots: vec![PriceSlot { start: "00:00".into(), name: "Base".into(), price: 0.2 }] }],
            calendar: Calendar { day_start: "00:00".into(), weekdays: vec!["normal".into(); 7], colors: ColorProfiles::default() },
        };
        let mut given = serde_json::to_value(&before).unwrap();
        given.as_object_mut().unwrap().remove("export_price");
        given["subscription"] = json!(20.0);
        let answer = json!([{"from": "2026-08-01", "tariff": given}, {"from": "2026-02-01", "tariff": given}]);
        let out = grids(&answer, Some(&before)).unwrap();
        assert_eq!(out.iter().map(|(d, _)| d.to_string()).collect::<Vec<_>>(), vec!["2026-02-01", "2026-08-01"]);
        assert_eq!((out[0].1.subscription, out[0].1.export_price), (20.0, Some(0.05)));
        let mut wrong = given.clone();
        wrong["profiles"][0]["slots"][0]["price"] = json!(270.0);
        assert!(grids(&json!([{"from": "2026-08-01", "tariff": wrong}]), None).is_err(), "a price per MWh");
    }
}
