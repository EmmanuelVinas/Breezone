//! Updates of Breezone itself (issue #40), for administrators.

use crate::auth::AdminUser;
use crate::error::{ApiError, ApiResult};
use crate::update::UpdateView;
use crate::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;

/// The running version, the latest release and whether it can be installed from here.
pub async fn update_status(State(state): State<AppState>, _admin: AdminUser) -> Json<UpdateView> {
    Json(state.updater.view())
}

/// Looks for a release now (otherwise once a day).
pub async fn check(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<Json<UpdateView>> {
    state.updater.check().await.map(Json).map_err(|e| {
        ApiError::bad_gateway(crate::text!(
            "Impossible de consulter les versions de Breezone : {0}",
            "Cannot read the Breezone releases: {0}",
            "No se pueden consultar las versiones de Breezone: {0}",
            e
        ))
    })
}

#[derive(serde::Deserialize)]
pub struct ChannelInput {
    pub beta: bool,
}

/// Joins or leaves the beta channel (pre-releases). The release found on the other channel is
/// forgotten: the client then looks again (`POST /api/system/update/check`), or the daily check does.
pub async fn set_channel(State(state): State<AppState>, _admin: AdminUser, Json(input): Json<ChannelInput>) -> ApiResult<Json<UpdateView>> {
    if input.beta {
        crate::db::set_setting(&state.db, crate::update::CHANNEL_SETTING, "beta").await?;
    } else {
        crate::db::delete_setting(&state.db, crate::update::CHANNEL_SETTING).await?;
    }
    state.updater.set_beta(input.beta);
    Ok(Json(state.updater.view()))
}

#[derive(serde::Deserialize)]
pub struct AutoInput {
    pub auto: bool,
}

/// Installs the releases on their own (checked every hour), or stops.
pub async fn set_auto(State(state): State<AppState>, _admin: AdminUser, Json(input): Json<AutoInput>) -> ApiResult<Json<UpdateView>> {
    if input.auto {
        crate::db::set_setting(&state.db, crate::update::AUTO_SETTING, "on").await?;
    } else {
        crate::db::delete_setting(&state.db, crate::update::AUTO_SETTING).await?;
    }
    state.updater.set_auto(input.auto);
    Ok(Json(state.updater.view()))
}

/// Installs the latest release, then restarts on it. Answers at once; the progress shows in
/// `GET /api/system/update`, and the server comes back with its new version.
pub async fn install(State(state): State<AppState>, AdminUser(admin): AdminUser) -> ApiResult<(StatusCode, Json<UpdateView>)> {
    state.updater.start_install(state.db.clone(), state.hub.clone(), admin.username.clone()).map_err(ApiError::conflict)?;
    Ok((StatusCode::ACCEPTED, Json(state.updater.view())))
}

/// The configuration of this server as a file (no secret, no history): `breezone-config-<date>.json`.
pub async fn export_config(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<impl axum::response::IntoResponse> {
    let file = crate::backup::export(&state.db, env!("CARGO_PKG_VERSION")).await?;
    let date = chrono::Local::now().format("%Y-%m-%d");
    let disposition = format!("attachment; filename=\"breezone-config-{date}.json\"");
    Ok(([(axum::http::header::CONTENT_DISPOSITION, disposition)], Json(file)))
}

/// Replaces the configuration with an exported one, then takes it into account at once.
pub async fn import_config(State(state): State<AppState>, AdminUser(admin): AdminUser, Json(file): Json<serde_json::Value>) -> ApiResult<Json<crate::backup::Imported>> {
    use crate::backup::ImportError;
    let imported = crate::backup::import(&state.db, &file, admin.id).await.map_err(|e| match e {
        ImportError::Invalid(why) => ApiError::bad_request(crate::text!(
            "Ce fichier n'est pas une configuration Breezone valable : {0}",
            "This file is not a valid Breezone configuration: {0}",
            "Este archivo no es una configuración Breezone válida: {0}",
            why
        )),
        ImportError::Newer => ApiError::bad_request(crate::text!(
            "Cette configuration vient d'une version plus récente de Breezone : mettez d'abord ce serveur à jour.",
            "This configuration comes from a newer Breezone: update this server first.",
            "Esta configuración viene de una versión más reciente de Breezone: actualice primero este servidor."
        )),
        ImportError::Db(e) => e.into(),
    })?;
    // A configuration without a home of its own still leaves one to the modules.
    crate::db::ensure_home(&state.db).await?;
    state.hub.reload_installations().await?;
    state.drivers.reload().await?;
    state.updater.set_beta(crate::db::get_setting(&state.db, crate::update::CHANNEL_SETTING).await?.as_deref() == Some("beta"));
    state.updater.set_auto(crate::db::get_setting(&state.db, crate::update::AUTO_SETTING).await?.as_deref() == Some("on"));
    let _ = crate::db::insert_event(
        &state.db,
        "system",
        "info",
        None,
        Some(&admin.username),
        &crate::text!("Configuration importée", "Configuration imported", "Configuración importada"),
        None,
    )
    .await;
    Ok(Json(imported))
}

#[derive(serde::Serialize)]
pub struct HistoryView {
    #[serde(flatten)]
    pub retention: crate::retention::Retention,
    /// What the environment sets: the value of "by default".
    pub defaults: crate::retention::Retention,
    /// Hourly summaries are kept that long, or as long as the detail if longer; daily ones for good.
    pub hourly_days: i64,
    pub size: crate::retention::DbSize,
}

async fn history_view(state: &AppState) -> ApiResult<HistoryView> {
    let retention = crate::retention::get(&state.db, &state.cfg).await?;
    let defaults = crate::retention::Retention { history_days: state.cfg.history_retention_days, events_days: state.cfg.events_retention_days };
    let size = crate::retention::db_size(&state.db, &state.cfg.data_dir.join("breezone.db")).await?;
    Ok(HistoryView { retention, defaults, hourly_days: crate::rollup::HOURLY_DAYS.max(retention.history_days), size })
}

/// How long the history and the events are kept, and the size of the database.
pub async fn history(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<Json<HistoryView>> {
    history_view(&state).await.map(Json)
}

/// Changes how long the history and the events are kept. A shorter time deletes the older rows at
/// the next hourly cleanup.
pub async fn set_history(State(state): State<AppState>, AdminUser(admin): AdminUser, Json(input): Json<crate::retention::Retention>) -> ApiResult<Json<HistoryView>> {
    use crate::retention::{EVENTS_DAYS, HISTORY_DAYS};
    if !HISTORY_DAYS.contains(&input.history_days) || !EVENTS_DAYS.contains(&input.events_days) {
        return Err(ApiError::bad_request(crate::text!(
            "L'historique se garde de {0} à {1} jours, le journal de {2} à {3} jours.",
            "History is kept from {0} to {1} days, the log from {2} to {3} days.",
            "El historial se guarda de {0} a {1} días, el registro de {2} a {3} días.",
            HISTORY_DAYS.start(),
            HISTORY_DAYS.end(),
            EVENTS_DAYS.start(),
            EVENTS_DAYS.end()
        )));
    }
    let before = crate::retention::get(&state.db, &state.cfg).await?;
    crate::retention::set(&state.db, &state.cfg, input).await?;
    if before != input {
        let _ = crate::db::insert_event(
            &state.db,
            "system",
            "info",
            None,
            Some(&admin.username),
            &crate::text!(
                "Historique gardé {0} jours, journal {1} jours",
                "History kept {0} days, log {1} days",
                "Historial guardado {0} días, registro {1} días",
                input.history_days,
                input.events_days
            ),
            None,
        )
        .await;
    }
    history_view(&state).await.map(Json)
}

/// The last errors of the server, the newest first.
pub async fn incidents(_admin: AdminUser) -> Json<Vec<crate::incidents::Incident>> {
    Json(crate::incidents::list())
}
