//! The dashboards of the pages of the installations (see `dashboard`).

use super::*;

/// The layout of a page of an installation: its default (`user`: `None`) or a user's own.
pub async fn dashboard(db: &Db, installation_id: i64, page: &str, user: Option<i64>) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT layout FROM dashboards WHERE installation_id = ? AND page = ? AND IFNULL(user_id, 0) = IFNULL(?, 0)")
        .bind(installation_id)
        .bind(page)
        .bind(user)
        .fetch_optional(db)
        .await
}

pub async fn set_dashboard(db: &Db, installation_id: i64, page: &str, user: Option<i64>, layout: &str) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO dashboards (installation_id, page, user_id, layout, updated_at) VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT (installation_id, page, IFNULL(user_id, 0)) DO UPDATE SET layout = excluded.layout, updated_at = excluded.updated_at",
    )
    .bind(installation_id)
    .bind(page)
    .bind(user)
    .bind(layout)
    .bind(now())
    .execute(db)
    .await?;
    Ok(())
}

/// `true` when there was one.
pub async fn delete_dashboard(db: &Db, installation_id: i64, page: &str, user: Option<i64>) -> sqlx::Result<bool> {
    let done = sqlx::query("DELETE FROM dashboards WHERE installation_id = ? AND page = ? AND IFNULL(user_id, 0) = IFNULL(?, 0)")
        .bind(installation_id)
        .bind(page)
        .bind(user)
        .execute(db)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Removes from every page the blocks that show one of these devices (`config.device_id`): a
/// removed source, or devices gone from it, leave no « device unavailable » behind.
pub async fn drop_device_blocks(db: &Db, devices: &[i64]) -> sqlx::Result<()> {
    if devices.is_empty() {
        return Ok(());
    }
    let rows: Vec<(i64, String)> = sqlx::query_as("SELECT id, layout FROM dashboards").fetch_all(db).await?;
    for (id, text) in rows {
        let Ok(mut layout) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let Some(blocks) = layout["blocks"].as_array_mut() else { continue };
        let before = blocks.len();
        blocks.retain(|b| !b["config"]["device_id"].as_i64().is_some_and(|d| devices.contains(&d)));
        if blocks.len() != before {
            sqlx::query("UPDATE dashboards SET layout = ?, updated_at = ? WHERE id = ?").bind(layout.to_string()).bind(now()).bind(id).execute(db).await?;
        }
    }
    Ok(())
}
