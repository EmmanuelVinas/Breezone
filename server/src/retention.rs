//! How long the history and the events are kept. An administrator sets it from the web UI; until
//! then (or once set back to it) the environment decides (`BREEZONE_HISTORY_RETENTION_DAYS`,
//! `BREEZONE_EVENTS_RETENTION_DAYS`).

use crate::config::Config;
use crate::db::{self, Db};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;
use std::path::Path;

pub const HISTORY_SETTING: &str = "retention.history_days";
pub const EVENTS_SETTING: &str = "retention.events_days";
pub const HISTORY_DAYS: RangeInclusive<i64> = 7..=5 * 365;
pub const EVENTS_DAYS: RangeInclusive<i64> = 7..=730;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Retention {
    pub history_days: i64,
    pub events_days: i64,
}

async fn read(db: &Db, key: &str, range: &RangeInclusive<i64>) -> sqlx::Result<Option<i64>> {
    Ok(db::get_setting(db, key).await?.and_then(|v| v.parse::<i64>().ok()).map(|d| d.clamp(*range.start(), *range.end())))
}

/// What applies now.
pub async fn get(db: &Db, cfg: &Config) -> sqlx::Result<Retention> {
    Ok(Retention {
        history_days: read(db, HISTORY_SETTING, &HISTORY_DAYS).await?.unwrap_or(cfg.history_retention_days),
        events_days: read(db, EVENTS_SETTING, &EVENTS_DAYS).await?.unwrap_or(cfg.events_retention_days),
    })
}

/// Keeps `r`; a value equal to the environment's is not stored, so that the environment decides again.
pub async fn set(db: &Db, cfg: &Config, r: Retention) -> sqlx::Result<()> {
    for (key, value, default) in [(HISTORY_SETTING, r.history_days, cfg.history_retention_days), (EVENTS_SETTING, r.events_days, cfg.events_retention_days)] {
        if value == default {
            db::delete_setting(db, key).await?;
        } else {
            db::set_setting(db, key, &value.to_string()).await?;
        }
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct DbSize {
    /// The database file.
    pub file_bytes: u64,
    /// Pages left free by deleted rows: reused by the next writes, the file does not shrink.
    pub free_bytes: u64,
    /// The write-ahead log beside it.
    pub wal_bytes: u64,
}

pub async fn db_size(db: &Db, path: &Path) -> sqlx::Result<DbSize> {
    let page_size: i64 = sqlx::query_scalar("PRAGMA page_size").fetch_one(db).await?;
    let free_pages: i64 = sqlx::query_scalar("PRAGMA freelist_count").fetch_one(db).await?;
    let len = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    Ok(DbSize { file_bytes: len(path), free_bytes: (page_size * free_pages).max(0) as u64, wal_bytes: len(Path::new(&wal)) })
}
