//! Settings › Accounts: the linked accounts (see `accounts`), administrators only.

use crate::accounts::{self, AccountView};
use crate::auth::{AdminUser, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::Value;

pub async fn list(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<Json<Vec<AccountView>>> {
    Ok(Json(accounts::list(&state).await?))
}

/// What connecting Forecast.Solar takes (the modules that are an account take the fields of their
/// form; Airzone is connected from its module).
#[derive(Deserialize, Default)]
pub struct ConnectInput {
    /// Forecast.Solar: the panels (peak power in kWp, tilt, orientation) and its optional key.
    #[serde(default)]
    pub kwp: String,
    #[serde(default)]
    pub declination: String,
    #[serde(default)]
    pub azimuth: String,
    #[serde(default)]
    pub api_key: String,
}

pub async fn connect(State(state): State<AppState>, AdminUser(user): AdminUser, Path(kind): Path<String>, Json(fields): Json<Value>) -> ApiResult<Json<AccountView>> {
    let input: ConnectInput = serde_json::from_value(fields.clone()).map_err(|e| ApiError::bad_request(e.to_string()))?;
    match kind.as_str() {
        // Its panels, with the position of the home.
        accounts::forecast_solar::KIND => accounts::forecast_solar::connect(&state, &input.kwp, &input.declination, &input.azimuth, &input.api_key).await?,
        // A module run by the host checks its account itself, from the fields of its form.
        k if accounts::is_module_account(k) => {
            accounts::connect_module(&state, k, &fields).await?;
            // A year of the meter at once: the history and its costs are there from the start.
            if k == accounts::linky::KIND {
                if let Err(e) = accounts::linky::refresh_from(&state, 365).await {
                    tracing::warn!("Linky not read: {}", e.message.en);
                }
            }
        }
        crate::cloud::ACCOUNT => return Err(ApiError::bad_request("le compte Airzone se connecte depuis Réglages › Modules › Airzone")),
        _ => return Err(ApiError::not_found("unknown account")),
    }
    log(&state, &user.username, &kind, true).await;
    Ok(Json(accounts::view(&state, &kind).await?))
}

/// Uses the account once more: its state says whether it still works.
pub async fn test(State(state): State<AppState>, AdminUser(user): AdminUser, Path(kind): Path<String>) -> ApiResult<Json<AccountView>> {
    let result = match kind.as_str() {
        accounts::forecast_solar::KIND => accounts::forecast_solar::test(&state).await,
        k if accounts::is_module_account(k) => accounts::test_module(&state, k).await,
        crate::cloud::ACCOUNT => crate::cloud::sync_stored(&state, &user.username).await.map(|_| ()),
        k if accounts::gives_weather(k) => state.weather.test(k).await.map_err(|e| ApiError::bad_gateway(crate::i18n::Text::plain(e))),
        _ => return Err(ApiError::not_found("unknown account")),
    };
    // The view tells what failed (its last error): the test itself answers with it.
    if let Err(e) = result {
        tracing::info!("account {kind} tested: {}", e.message.en);
    }
    Ok(Json(accounts::view(&state, &kind).await?))
}

#[derive(Deserialize)]
pub struct EnabledInput {
    pub enabled: bool,
}

/// Switches an account or a service on or off, without forgetting it: what uses it does as if it
/// were not set (the Netatmo or EZVIZ module stops, the Tempo colours come from the public relay…).
pub async fn set_enabled(State(state): State<AppState>, AdminUser(user): AdminUser, Path(kind): Path<String>, Json(input): Json<EnabledInput>) -> ApiResult<Json<AccountView>> {
    if !accounts::is_kind(&kind) {
        return Err(ApiError::not_found("unknown account"));
    }
    crate::db::set_account_enabled(&state.db, &kind, input.enabled).await?;
    if accounts::comes_with_account(&kind) {
        for s in crate::db::list_sources(&state.db).await?.into_iter().filter(|s| s.driver == kind) {
            crate::db::update_source(&state.db, s.id, &s.name, &s.config, input.enabled).await?;
        }
        state.drivers.reload().await?;
    }
    if accounts::gives_weather(&kind) {
        let weather = state.weather.clone();
        tokio::spawn(async move { weather.refresh().await });
    }
    let text = if input.enabled {
        crate::text!("{0} activé", "{0} switched on", "{0} activado", kind.clone())
    } else {
        crate::text!("{0} désactivé", "{0} switched off", "{0} desactivado", kind.clone())
    };
    state.hub.log("system", "info", None, Some(&user.username), text, None).await;
    Ok(Json(accounts::view(&state, &kind).await?))
}

#[derive(Deserialize)]
pub struct PrimaryInput {
    /// "weather.forecast@1.0", as the account's `services` give it.
    pub contract: String,
    pub primary: bool,
}

/// Makes a service the main one for a contract that other modules answer too (the former main
/// one goes in relief), or puts it in relief.
pub async fn set_primary(State(state): State<AppState>, AdminUser(user): AdminUser, Path(kind): Path<String>, Json(input): Json<PrimaryInput>) -> ApiResult<Json<AccountView>> {
    if !crate::modules::shared_services(&state.db, &kind).await.iter().any(|(c, _)| *c == input.contract) {
        return Err(ApiError::not_found("no other module answers this contract"));
    }
    crate::modules::set_primary(&state.db, &input.contract, &kind, input.primary).await?;
    if accounts::gives_weather(&kind) {
        let weather = state.weather.clone();
        tokio::spawn(async move { weather.refresh().await });
    }
    let text = if input.primary {
        crate::text!("{0} : source principale", "{0}: main source", "{0}: fuente principal", kind.clone())
    } else {
        crate::text!("{0} : en relève", "{0}: backup", "{0}: de respaldo", kind.clone())
    };
    state.hub.log("system", "info", None, Some(&user.username), text, None).await;
    Ok(Json(accounts::view(&state, &kind).await?))
}

pub async fn delete(State(state): State<AppState>, AdminUser(user): AdminUser, Path(kind): Path<String>) -> ApiResult<StatusCode> {
    if !accounts::is_kind(&kind) {
        return Err(ApiError::not_found("unknown account"));
    }
    if accounts::is_service_only(&kind) {
        return Err(ApiError::bad_request("la météo se désactive, elle ne se retire pas"));
    }
    if kind == crate::cloud::ACCOUNT {
        crate::cloud::forget(&state).await?;
    } else {
        if kind == accounts::forecast_solar::KIND {
            accounts::forecast_solar::forget(&state).await?;
        }
        crate::db::delete_account(&state.db, &kind).await?;
    }
    log(&state, &user.username, &kind, false).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn log(state: &AppState, actor: &str, kind: &str, connected: bool) {
    let text = if connected {
        crate::text!("compte {0} connecté", "{0} account connected", "cuenta {0} conectada", kind.to_string())
    } else {
        crate::text!("compte {0} retiré", "{0} account removed", "cuenta {0} retirada", kind.to_string())
    };
    state.hub.log("system", "info", None, Some(actor), text, None).await;
}

#[derive(Deserialize)]
pub struct LinkyQuery {
    #[serde(default = "thirty")]
    pub days: u64,
    pub installation_id: Option<i64>,
}

fn thirty() -> u64 {
    30
}

/// What Enedis measured (Linky), day by day with its cost: for those who see the energy.
pub async fn linky(State(state): State<AppState>, user: AuthUser, Query(q): Query<LinkyQuery>) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    crate::api::energy::reads_energy(&state, &user).await?;
    // A home another server shares: its readings are asked of that server (none when it does not
    // share them); they only make their own block here.
    if let Some(id) = q.installation_id {
        if let Some((node_id, remote_id)) = crate::api::price::shared_by_node(&state, id).await? {
            let asked = format!("linky?days={}&installation_id={remote_id}", q.days);
            let mut v = state.hub.node_accounts(node_id, &asked).await.unwrap_or_else(|| serde_json::json!({ "prm": null, "days": [] }));
            v["role"] = serde_json::json!(accounts::linky::Usage::None.as_str());
            return Ok(Json(v).into_response());
        }
    }
    Ok(Json(accounts::linky::view(&state, q.days, q.installation_id).await?).into_response())
}

#[derive(Deserialize)]
pub struct ReadInput {
    /// Forgets what was kept and reads the year again; otherwise the last days only.
    #[serde(default)]
    pub all: bool,
}

#[derive(serde::Serialize)]
pub struct ReadOutput {
    pub days: usize,
}

fn not_linked() -> ApiError {
    ApiError::bad_request(crate::text!("connectez d'abord le compte Linky", "connect the Linky account first", "conecta primero la cuenta Linky"))
}

/// Reads Enedis again now: the last days, or the whole year once what was kept is forgotten.
pub async fn linky_read(State(state): State<AppState>, AdminUser(user): AdminUser, Json(input): Json<ReadInput>) -> ApiResult<Json<ReadOutput>> {
    let days = if input.all { accounts::linky::read_again(&state).await? } else { accounts::linky::refresh(&state).await? };
    let days = days.ok_or_else(not_linked)?;
    if input.all {
        let text = crate::text!("relevés Linky relus ({0} jours)", "Linky readings read again ({0} days)", "lecturas Linky releídas ({0} días)", days.to_string());
        state.hub.log("system", "info", None, Some(&user.username), text, None).await;
    }
    Ok(Json(ReadOutput { days }))
}

/// The largest file exported from the Enedis customer area taken: years of half hours.
pub const CSV_MAX_BYTES: usize = 20 * 1024 * 1024;

#[derive(Deserialize)]
pub struct CsvQuery {
    /// Its name on the user's computer: it may tell the meter and what it measures.
    #[serde(default)]
    pub name: String,
}

/// Keeps what a file exported from the Enedis customer area holds.
pub async fn linky_csv(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Query(q): Query<CsvQuery>,
    body: axum::body::Bytes,
) -> ApiResult<Json<accounts::linky::Imported>> {
    let done = accounts::linky::import(&state, &q.name, &body).await?;
    let text = crate::text!(
        "fichier Enedis importé ({0} demi-heures)",
        "Enedis file imported ({0} half hours)",
        "archivo Enedis importado ({0} medias horas)",
        done.half_hours.to_string()
    );
    state.hub.log("system", "info", None, Some(&user.username), text, None).await;
    Ok(Json(done))
}

/// The Linky readings, for the node they are shared with: costed at the tariff of the installation
/// asked; the number of the meter is not given, only its last digits.
pub async fn shared_linky(State(state): State<AppState>, Query(q): Query<LinkyQuery>, auth: crate::api::federation::ShareAuth) -> ApiResult<Json<accounts::linky::LinkyView>> {
    crate::api::federation::accounts_shared(&auth, q.installation_id)?;
    let mut view = accounts::linky::view(&state, q.days, q.installation_id).await?;
    view.prm = view.prm.map(|p| {
        let tail: String = p.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
        format!("…{tail}")
    });
    Ok(Json(view))
}
