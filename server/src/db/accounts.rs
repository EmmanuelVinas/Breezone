//! Linked accounts (see `accounts`), and what Enedis measured through one (Linky).

use super::*;

#[derive(Debug, Clone, FromRow)]
pub struct AccountRow {
    pub kind: String,
    pub config: String,
    pub secret: Option<String>,
    pub state: String,
    pub last_error: Option<String>,
    pub last_ok: Option<i64>,
    pub expires_at: Option<i64>,
    pub updated_at: i64,
    /// Switched on: what uses it may use it.
    pub enabled: bool,
}

const COLUMNS: &str = "kind, config, secret, state, last_error, last_ok, expires_at, updated_at, enabled";

pub async fn list_accounts(db: &Db) -> sqlx::Result<Vec<AccountRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {COLUMNS} FROM accounts ORDER BY id"))).fetch_all(db).await
}

pub async fn account(db: &Db, kind: &str) -> sqlx::Result<Option<AccountRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {COLUMNS} FROM accounts WHERE kind = ?"))).bind(kind).fetch_optional(db).await
}

/// Creates or replaces the configuration and secrets of an account (its state is kept).
pub async fn save_account(db: &Db, kind: &str, config: &str, secret: Option<&str>, expires_at: Option<i64>) -> sqlx::Result<()> {
    let now = now();
    sqlx::query(
        "INSERT INTO accounts (kind, config, secret, expires_at, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?) \
         ON CONFLICT (kind) DO UPDATE SET config = excluded.config, secret = excluded.secret, expires_at = excluded.expires_at, updated_at = excluded.updated_at",
    )
    .bind(kind)
    .bind(config)
    .bind(secret)
    .bind(expires_at)
    .bind(now)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

/// What the last use of an account said: `error` none means it worked.
/// Changes what is not secret in an account (a choice of the user beside its form).
pub async fn set_account_config(db: &Db, kind: &str, config: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE accounts SET config = ?, updated_at = ? WHERE kind = ?").bind(config).bind(now()).bind(kind).execute(db).await?;
    Ok(())
}

pub async fn set_account_state(db: &Db, kind: &str, state: &str, error: Option<&str>) -> sqlx::Result<()> {
    let now = now();
    sqlx::query("UPDATE accounts SET state = ?, last_error = ?, last_ok = CASE WHEN ? IS NULL THEN ? ELSE last_ok END WHERE kind = ?")
        .bind(state)
        .bind(error)
        .bind(error)
        .bind(now)
        .bind(kind)
        .execute(db)
        .await?;
    Ok(())
}

/// Switches an account or a service on or off, without forgetting it.
pub async fn set_account_enabled(db: &Db, kind: &str, enabled: bool) -> sqlx::Result<()> {
    let now = now();
    sqlx::query("INSERT INTO accounts (kind, enabled, created_at, updated_at) VALUES (?, ?, ?, ?) ON CONFLICT (kind) DO UPDATE SET enabled = excluded.enabled, updated_at = excluded.updated_at")
        .bind(kind)
        .bind(enabled)
        .bind(now)
        .bind(now)
        .execute(db)
        .await?;
    Ok(())
}

/// A service without credentials gets its row the first time it is used, to note how it went.
pub async fn keep_service(db: &Db, kind: &str) -> sqlx::Result<()> {
    let now = now();
    sqlx::query("INSERT INTO accounts (kind, state, created_at, updated_at) VALUES (?, 'unknown', ?, ?) ON CONFLICT (kind) DO NOTHING")
        .bind(kind)
        .bind(now)
        .bind(now)
        .execute(db)
        .await?;
    Ok(())
}

/// Whether an account or a service is switched on (on when never set).
pub async fn account_enabled(db: &Db, kind: &str) -> bool {
    !matches!(account(db, kind).await, Ok(Some(a)) if !a.enabled)
}

pub async fn delete_account(db: &Db, kind: &str) -> sqlx::Result<bool> {
    Ok(sqlx::query("DELETE FROM accounts WHERE kind = ?").bind(kind).execute(db).await?.rows_affected() > 0)
}

/// Energy of local days (Wh), `None` for what Enedis did not give.
pub async fn set_linky_day(db: &Db, prm: &str, day: &str, consumption: Option<f64>, production: Option<f64>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO linky_days (prm, day, consumption, production) VALUES (?, ?, ?, ?) \
         ON CONFLICT (prm, day) DO UPDATE SET consumption = COALESCE(excluded.consumption, consumption), production = COALESCE(excluded.production, production)",
    )
    .bind(prm)
    .bind(day)
    .bind(consumption)
    .bind(production)
    .execute(db)
    .await?;
    Ok(())
}

/// The consumption of a day, unless Enedis already gave it: whether it was added.
pub async fn fill_linky_day(db: &Db, prm: &str, day: &str, consumption: f64) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "INSERT INTO linky_days (prm, day, consumption) VALUES (?, ?, ?) \
         ON CONFLICT (prm, day) DO UPDATE SET consumption = excluded.consumption WHERE consumption IS NULL",
    )
    .bind(prm)
    .bind(day)
    .bind(consumption)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Forgets the days and half hours kept of a meter.
pub async fn clear_linky(db: &Db, prm: &str) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM linky_days WHERE prm = ?").bind(prm).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM linky_curve WHERE prm = ?").bind(prm).execute(&mut *tx).await?;
    tx.commit().await
}

/// (day, consumption Wh, production Wh) from `from` to `until` (both included).
pub async fn linky_days(db: &Db, prm: &str, from: &str, until: &str) -> sqlx::Result<Vec<(String, Option<f64>, Option<f64>)>> {
    sqlx::query_as("SELECT day, consumption, production FROM linky_days WHERE prm = ? AND day >= ? AND day <= ? ORDER BY day").bind(prm).bind(from).bind(until).fetch_all(db).await
}

/// The first day Linky measured something of the meter.
pub async fn linky_first_day(db: &Db, prm: &str) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT MIN(day) FROM linky_days WHERE prm = ? AND (consumption IS NOT NULL OR production IS NOT NULL)").bind(prm).fetch_one(db).await
}

/// The mean power of each half hour, from points that may be closer (some meters are read every
/// 10 or 15 minutes).
fn by_half_hour(points: &[(i64, f64)]) -> Vec<(i64, f64)> {
    let mut sums = std::collections::BTreeMap::<i64, (f64, f64)>::new();
    for (ts, power) in points {
        let s = sums.entry(ts - ts.rem_euclid(1800)).or_default();
        *s = (s.0 + power, s.1 + 1.0);
    }
    sums.into_iter().map(|(ts, (sum, n))| (ts, sum / n)).collect()
}

/// Keeps the half hours of `points`, in place of what was known of each.
pub async fn set_linky_curve(db: &Db, prm: &str, points: &[(i64, f64)]) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    for (ts, power) in by_half_hour(points) {
        sqlx::query("DELETE FROM linky_curve WHERE prm = ? AND ts > ? AND ts < ?").bind(prm).bind(ts).bind(ts + 1800).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO linky_curve (prm, ts, power) VALUES (?, ?, ?) ON CONFLICT (prm, ts) DO UPDATE SET power = excluded.power")
            .bind(prm)
            .bind(ts)
            .bind(power)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

/// (start of the half hour, mean power W) from `from` (included) to `until` (excluded).
pub async fn linky_curve(db: &Db, prm: &str, from: i64, until: i64) -> sqlx::Result<Vec<(i64, f64)>> {
    let points: Vec<(i64, f64)> =
        sqlx::query_as("SELECT ts, power FROM linky_curve WHERE prm = ? AND ts >= ? AND ts < ? ORDER BY ts").bind(prm).bind(from).bind(until).fetch_all(db).await?;
    // Versions before 0.17.1 kept closer points as they came.
    Ok(by_half_hour(&points))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meter_read_every_ten_minutes_keeps_its_energy() {
        // 1 kW over an hour, every 10 minutes: two half hours of 1 kW, not six.
        let points: Vec<(i64, f64)> = (0..6).map(|i| (7200 + i * 600, 1000.0)).collect();
        assert_eq!(by_half_hour(&points), [(7200, 1000.0), (9000, 1000.0)]);
        assert_eq!(by_half_hour(&[(7200, 600.0), (7800, 900.0), (8400, 1200.0)]), [(7200, 900.0)]);
    }
}
