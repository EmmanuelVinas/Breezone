//! The colour of the Tempo days (EDF), for the tariffs whose calendar follows it (roadmap E32).
//!
//! Asked of the modules that give it (`tariff.day_color@1`, the main one first): today and
//! tomorrow every half hour (tomorrow's is announced in the morning), and the days of the season
//! once, so that the costs of the past days are right. Nothing is asked while no tariff, and no
//! charging profile, follows colours.

use crate::db;
use crate::price::{Calendar, DayColor, Tariff};
use crate::AppState;
use chrono::{Datelike, NaiveDate};
use std::collections::HashMap;
use std::time::Duration;

/// Red and white days of a season (1 September to 31 August).
pub const RED_DAYS: i64 = 22;
pub const WHITE_DAYS: i64 = 43;

pub fn name(c: DayColor) -> &'static str {
    match c {
        DayColor::Blue => "blue",
        DayColor::White => "white",
        DayColor::Red => "red",
    }
}

fn parse(text: &str) -> Option<DayColor> {
    match text {
        "blue" => Some(DayColor::Blue),
        "white" => Some(DayColor::White),
        "red" => Some(DayColor::Red),
        _ => None,
    }
}

/// The first day of the season of `day` (1 September).
pub fn season_start(day: NaiveDate) -> NaiveDate {
    let year = if day.month() >= 9 { day.year() } else { day.year() - 1 };
    NaiveDate::from_ymd_opt(year, 9, 1).unwrap_or(day)
}

/// Whether a calendar follows the colour of the days.
pub fn colored(c: &Calendar) -> bool {
    [&c.colors.blue, &c.colors.white, &c.colors.red].into_iter().any(Option::is_some)
}

/// Whether a tariff of the home follows the colour of the days.
pub fn followed(tariffs: &[Tariff]) -> bool {
    tariffs.iter().any(|t| colored(&t.calendar))
}

/// The colours known from `from` to `until` (both included).
pub async fn colors(db: &db::Db, from: NaiveDate, until: NaiveDate) -> sqlx::Result<HashMap<NaiveDate, DayColor>> {
    let f = |d: NaiveDate| d.format("%Y-%m-%d").to_string();
    Ok(db::day_colors(db, &f(from), &f(until)).await?.into_iter().filter_map(|(day, c)| Some((NaiveDate::parse_from_str(&day, "%Y-%m-%d").ok()?, parse(&c)?))).collect())
}

/// Reads today's and tomorrow's colours, and the season's when it is missing.
pub async fn refresh(state: &AppState) -> anyhow::Result<()> {
    let tariffs: Vec<Tariff> = db::all_tariffs(&state.db).await?.into_iter().filter_map(|json| serde_json::from_str(&json).ok()).collect();
    if !followed(&tariffs) {
        return Ok(());
    }
    let today = crate::rollup::local_day(db::now(), state.cfg.timezone);
    let start = season_start(today);
    let season = today > start && colors(&state.db, start, start).await?.is_empty();
    let from = if season { start } else { today };
    let asked = serde_json::json!({"from": from.to_string(), "until": (today + chrono::Days::new(1)).to_string()});
    match crate::modules::ask_service(&state.db, "tariff.day_color@1", "colors", &asked).await {
        Some(Ok(list)) => {
            let mut n = 0;
            for d in list.as_array().into_iter().flatten() {
                if let (Some(day), Some(color)) = (d["day"].as_str(), d["color"].as_str()) {
                    db::set_day_color(&state.db, day, color).await?;
                    n += 1;
                }
            }
            if season {
                tracing::info!("Tempo: {n} days of the season read");
            }
            Ok(())
        }
        Some(Err(e)) => anyhow::bail!("{e}"),
        None => Ok(()),
    }
}

pub async fn run_loop(state: AppState) {
    loop {
        if let Err(e) = refresh(&state).await {
            tracing::warn!("Tempo colours not read: {e:#}");
        }
        tokio::time::sleep(Duration::from_secs(30 * 60)).await;
    }
}
