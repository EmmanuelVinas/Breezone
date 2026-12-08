//! When the rules happen on a day, for the day's timeline: the times and sun events they start at,
//! and the hours the sun is on the façades they watch.

use super::{Automation, Context, Trigger, FACADE_HALF_WIDTH, FACADE_MIN_ELEVATION};
use chrono::NaiveDate;

/// How finely the sun is followed over a day (seconds).
const STEP: i64 = 300;

/// A moment a rule starts at, or a stretch it holds for.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub at: i64,
    pub until: Option<i64>,
    pub trigger: &'static str,
}

/// The first and last second of a local day.
pub fn bounds(day: NaiveDate, ctx: &Context) -> Option<(i64, i64)> {
    let start = day.and_hms_opt(0, 0, 0)?.and_local_timezone(ctx.tz).earliest()?.timestamp();
    let end = day.succ_opt()?.and_hms_opt(0, 0, 0)?.and_local_timezone(ctx.tz).earliest()?.timestamp();
    Some((start, end - 1))
}

/// What starts a rule, in a word.
pub fn kind(trigger: &Trigger) -> &'static str {
    match trigger {
        Trigger::Time { .. } => "time",
        Trigger::Sun { .. } | Trigger::Daylight { .. } => "sun",
        Trigger::Facade { .. } => "facade",
        _ => "event",
    }
}

/// When the triggers of a rule happen on a local day; `ctx` is seen from the rule's place.
pub fn slots(rule: &Automation, day: NaiveDate, ctx: &Context) -> Vec<Slot> {
    let mut out = vec![];
    for t in &rule.triggers {
        match t {
            Trigger::Time { .. } | Trigger::Sun { .. } => out.extend(t.occurrence(day, ctx).map(|at| Slot { at, until: None, trigger: kind(t) })),
            Trigger::Facade { facing } => out.extend(on_facade(*facing, day, ctx)),
            _ => {}
        }
    }
    out.sort_by_key(|s| s.at);
    out
}

/// The stretches of a day the sun is on a façade facing `facing`.
fn on_facade(facing: u32, day: NaiveDate, ctx: &Context) -> Vec<Slot> {
    let (Some((lat, lon)), Some((start, end))) = (ctx.coords, bounds(day, ctx)) else { return vec![] };
    let lit = |ts: i64| {
        let (elevation, azimuth) = crate::weather::position(ts, lat, lon);
        let off = (azimuth - facing as f64).rem_euclid(360.0);
        elevation >= FACADE_MIN_ELEVATION && off.min(360.0 - off) <= FACADE_HALF_WIDTH
    };
    let mut out = vec![];
    let mut from: Option<i64> = None;
    let mut ts = start;
    while ts <= end {
        match (lit(ts), from) {
            (true, None) => from = Some(ts),
            (false, Some(f)) => {
                out.push(Slot { at: f, until: Some(ts), trigger: "facade" });
                from = None;
            }
            _ => {}
        }
        ts += STEP;
    }
    if let Some(f) = from {
        out.push(Slot { at: f, until: Some(end), trigger: "facade" });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context {
        super::super::tests::ctx(0, 0.0, 20.0)
    }

    fn rule(triggers: Vec<Trigger>) -> Automation {
        Automation { triggers, joined: Default::default(), conditions: vec![], actions: vec![], otherwise: vec![], mode: Default::default(), over: vec![] }
    }

    #[test]
    fn a_time_trigger_happens_on_its_days_only() {
        let c = ctx();
        let r = rule(vec![Trigger::Time { time: "07:30".into(), days: vec![1] }]);
        let monday = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        let slots = slots(&r, monday, &c);
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].trigger, "time");
        assert_eq!(c.local(slots[0].at).format("%H:%M").to_string(), "07:30");
        assert!(super::slots(&r, monday.succ_opt().unwrap(), &c).is_empty());
    }

    #[test]
    fn the_sun_reaches_a_south_facade_around_noon() {
        let c = ctx();
        let r = rule(vec![Trigger::Facade { facing: 180 }]);
        let slots = slots(&r, NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(), &c);
        assert_eq!(slots.len(), 1);
        let (from, until) = (c.local(slots[0].at), c.local(slots[0].until.unwrap()));
        assert!(from.format("%H").to_string().as_str() < "11", "{from}");
        assert!(until.format("%H").to_string().as_str() > "14", "{until}");
        // A façade facing north gets no sun in December.
        assert!(super::slots(&rule(vec![Trigger::Facade { facing: 0 }]), NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(), &c).is_empty());
    }
}
