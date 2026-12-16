//! Events (activity feed).

use super::*;

/// An entry of the activity feed; its message is serialized in the reader's language.
#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub id: i64,
    pub ts: i64,
    pub kind: String,
    pub level: String,
    pub installation_id: Option<i64>,
    pub actor: Option<String>,
    pub message: Text,
    pub data: Option<String>,
}

#[derive(FromRow)]
struct EventRow {
    id: i64,
    ts: i64,
    kind: String,
    level: String,
    installation_id: Option<i64>,
    actor: Option<String>,
    message: String,
    message_en: Option<String>,
    message_es: Option<String>,
    data: Option<String>,
}

impl From<EventRow> for Event {
    fn from(r: EventRow) -> Event {
        let message = Text { en: r.message_en.unwrap_or_else(|| r.message.clone()), es: r.message_es.unwrap_or_else(|| r.message.clone()), fr: r.message };
        Event { id: r.id, ts: r.ts, kind: r.kind, level: r.level, installation_id: r.installation_id, actor: r.actor, message, data: r.data }
    }
}

pub async fn insert_event(
    db: &Db,
    kind: &str,
    level: &str,
    installation_id: Option<i64>,
    actor: Option<&str>,
    message: &Text,
    data: Option<&serde_json::Value>,
) -> sqlx::Result<Event> {
    sqlx::query_as::<_, EventRow>(
        "INSERT INTO events (ts, kind, level, installation_id, actor, message, message_en, message_es, data)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING *",
    )
    .bind(now())
    .bind(kind)
    .bind(level)
    .bind(installation_id)
    .bind(actor)
    .bind(&message.fr)
    .bind(&message.en)
    .bind(&message.es)
    .bind(data.map(|d| d.to_string()))
    .fetch_one(db)
    .await
    .map(Event::from)
}

/// What a user (role "user") is given in a home: everything, a part of the menu, a room or one
/// device, the zones of Airzone included.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceGrant {
    /// 0: this server; else the other Breezone server it receives (`nodes.id`).
    #[serde(default)]
    pub home: i64,
    /// "all" | "part" | "room" | "device"
    pub scope: String,
    /// The part ("climate", "lights"…, see `node_devices::PARTS`), the room id or the device id;
    /// empty for "all".
    #[serde(default, rename = "ref")]
    pub reference: String,
    /// "read" | "control" | "admin" (with "all" or the part "climate" only: also the settings of
    /// the Airzone installations of the home) | "none" (a device only: hidden from its part or its
    /// room)
    pub permission: String,
}

pub async fn user_grants(db: &Db, user_id: i64) -> sqlx::Result<Vec<DeviceGrant>> {
    let rows: Vec<(i64, String, String, String)> =
        sqlx::query_as("SELECT home, scope, ref, permission FROM user_grants WHERE user_id = ? ORDER BY home, scope, ref").bind(user_id).fetch_all(db).await?;
    Ok(rows.into_iter().map(|(home, scope, reference, permission)| DeviceGrant { home, scope, reference, permission }).collect())
}

/// The homes where a user may create and change routines and automations.
pub async fn user_routine_homes(db: &Db, user_id: i64) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar("SELECT home FROM user_homes WHERE user_id = ? AND routines = 1 ORDER BY home").bind(user_id).fetch_all(db).await
}

/// Replaces what a user is given, and the homes where they may change routines.
pub async fn set_user_grants(db: &Db, user_id: i64, grants: &[DeviceGrant], routines: &[i64]) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM user_grants WHERE user_id = ?").bind(user_id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM user_homes WHERE user_id = ?").bind(user_id).execute(&mut *tx).await?;
    for g in grants {
        sqlx::query("INSERT OR REPLACE INTO user_grants (user_id, home, scope, ref, permission) VALUES (?, ?, ?, ?, ?)")
            .bind(user_id)
            .bind(g.home)
            .bind(&g.scope)
            .bind(&g.reference)
            .bind(&g.permission)
            .execute(&mut *tx)
            .await?;
    }
    for home in routines {
        sqlx::query("INSERT OR REPLACE INTO user_homes (user_id, home, routines) VALUES (?, ?, 1)").bind(user_id).bind(home).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Where each device is, as an access to it is judged: (id, Airzone `source_ref`, installation,
/// room, home — 0 for this server, else the node it comes from).
pub async fn device_homes(db: &Db) -> sqlx::Result<Vec<(i64, String, Option<i64>, Option<i64>, i64)>> {
    sqlx::query_as(
        "SELECT d.id, d.source_ref, d.installation_id, d.room_id,
                COALESCE(i.node_id, CASE WHEN s.driver = 'breezone.node' THEN json_extract(s.config, '$.node') END, 0)
         FROM devices d LEFT JOIN installations i ON i.id = d.installation_id LEFT JOIN sources s ON s.id = d.source_id",
    )
    .fetch_all(db)
    .await
}

/// The home of each installation (0: this server, else the node it is reached through).
pub async fn installation_homes(db: &Db) -> sqlx::Result<Vec<(i64, i64)>> {
    sqlx::query_as("SELECT id, COALESCE(node_id, 0) FROM installations").fetch_all(db).await
}

/// Events, newest first. `visible`: only these installations (no system events); `None` = all.
pub async fn list_visible_events(db: &Db, limit: i64, before_id: Option<i64>, installation_id: Option<i64>, visible: Option<&[i64]>) -> sqlx::Result<Vec<Event>> {
    let Some(ids) = visible else { return list_events(db, limit, before_id, installation_id).await };
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let list = serde_json::to_string(ids).unwrap_or_else(|_| "[]".into());
    sqlx::query_as::<_, EventRow>(
        "SELECT * FROM events WHERE id < ? AND (? IS NULL OR installation_id = ?)
         AND installation_id IN (SELECT value FROM json_each(?)) ORDER BY id DESC LIMIT ?",
    )
    .bind(before_id.unwrap_or(i64::MAX))
    .bind(installation_id)
    .bind(installation_id)
    .bind(list)
    .bind(limit)
    .fetch_all(db)
    .await
    .map(|rows| rows.into_iter().map(Event::from).collect())
}

pub async fn list_events(db: &Db, limit: i64, before_id: Option<i64>, installation_id: Option<i64>) -> sqlx::Result<Vec<Event>> {
    sqlx::query_as::<_, EventRow>("SELECT * FROM events WHERE id < ? AND (? IS NULL OR installation_id = ?) ORDER BY id DESC LIMIT ?")
        .bind(before_id.unwrap_or(i64::MAX))
        .bind(installation_id)
        .bind(installation_id)
        .bind(limit)
        .fetch_all(db)
        .await
        .map(|rows| rows.into_iter().map(Event::from).collect())
}
