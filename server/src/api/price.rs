//! The price of electricity of an installation: its contract, its tariffs, and the price now.

use crate::access::Access;
use crate::auth::AuthUser;
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::price::{self, Contract, DayColor, Period, PriceAt, Tariff, Tariffs};
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize)]
pub struct TariffVersion {
    /// The local day it applies from ("YYYY-MM-DD").
    pub valid_from: String,
    pub tariff: Tariff,
}

#[derive(Serialize)]
pub struct TariffView {
    /// `None`: not set yet.
    pub contract: Option<Contract>,
    /// Oldest first.
    pub versions: Vec<TariffVersion>,
    /// This user may change them.
    pub can_edit: bool,
}

fn day(text: &str) -> ApiResult<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").map_err(|_| ApiError::bad_request("date: YYYY-MM-DD expected"))
}

/// The stored tariffs this version reads (one written by a newer version is left out).
async fn versions(state: &AppState, id: i64) -> ApiResult<Vec<TariffVersion>> {
    Ok(db::tariffs(&state.db, id).await?.into_iter().filter_map(|(valid_from, json)| serde_json::from_str(&json).ok().map(|tariff| TariffVersion { valid_from, tariff })).collect())
}

async fn view(state: &AppState, access: &Access, id: i64) -> ApiResult<TariffView> {
    tariff_view(state, id, access.manages(id)).await
}

/// The contract and tariffs of an installation of this server.
pub(crate) async fn tariff_view(state: &AppState, id: i64, can_edit: bool) -> ApiResult<TariffView> {
    Ok(TariffView { contract: db::contract(&state.db, id).await?, versions: versions(state, id).await?, can_edit })
}

/// An installation another server shares: what its accounts read is asked of that server.
pub(crate) async fn shared_by_node(state: &AppState, id: i64) -> ApiResult<Option<(i64, i64)>> {
    Ok(db::installation_by_id(&state.db, id).await?.and_then(|i| Some((i.node_id?, i.remote_id?))))
}

pub async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<Response> {
    let access = Access::of(&state.db, &user).await?;
    access.view(id)?;
    if let Some((node_id, remote_id)) = shared_by_node(&state, id).await? {
        // Set on the server it belongs to: read only here, nothing when it is not shared.
        let mut v = state.hub.node_accounts(node_id, &format!("electricity/{remote_id}")).await.unwrap_or_else(|| serde_json::json!({ "contract": null, "versions": [] }));
        v["can_edit"] = serde_json::json!(false);
        return Ok(Json(v).into_response());
    }
    Ok(Json(view(&state, &access, id).await?).into_response())
}

/// The administrators of the installation.
async fn manager(state: &AppState, user: &AuthUser, id: i64) -> ApiResult<Access> {
    let access = Access::of(&state.db, user).await?;
    access.manage(id)?;
    if shared_by_node(state, id).await?.is_some() {
        return Err(ApiError::conflict(crate::text!(
            "le prix de l'électricité de cette maison se règle sur le serveur Breezone qui la partage",
            "the price of the electricity of this home is set on the Breezone server that shares it",
            "el precio de la electricidad de esta casa se ajusta en el servidor Breezone que la comparte"
        )));
    }
    Ok(access)
}

/// The colours of the Tempo days, read soon after a tariff starts following them.
fn read_colors(state: &AppState) {
    let state = state.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::tempo::refresh(&state).await {
            tracing::warn!("Tempo colours not read: {e:#}");
        }
    });
}

pub async fn save_contract(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(contract): Json<Contract>) -> ApiResult<Json<TariffView>> {
    let access = manager(&state, &user, id).await?;
    price::validate_contract(&contract).map_err(ApiError::bad_request)?;
    // An offer of a module takes its prices: read before anything is kept.
    let contract = if contract.offer == "custom" {
        contract
    } else {
        let Some(offer) = crate::offers::offer_of(&state.db, &contract).await else {
            return Err(ApiError::bad_request(crate::text!(
                "aucun module actif ne propose cette offre",
                "no module switched on gives this offer",
                "ningún módulo activo ofrece esta oferta"
            )));
        };
        let contract = Contract { module: Some(offer.module), ..contract };
        crate::offers::sync_contract(&state, id, &contract).await.map_err(|e| {
            ApiError::bad_gateway(crate::text!("Prix de l'offre illisibles : {0}", "Prices of the offer not read: {0}", "Precios de la oferta no leídos: {0}", format!("{e:#}")))
        })?;
        contract
    };
    db::set_contract(&state.db, id, &contract).await?;
    read_colors(&state);
    Ok(Json(view(&state, &access, id).await?))
}

/// The offers of the modules (for the contract).
pub async fn offers(State(state): State<AppState>, _user: AuthUser) -> ApiResult<Json<Vec<crate::offers::Offer>>> {
    Ok(Json(crate::offers::list(&state.db).await))
}

/// The tariff from a day on (a new one, or the one of that day changed).
pub async fn save_tariff(State(state): State<AppState>, user: AuthUser, Path((id, from)): Path<(i64, String)>, Json(tariff): Json<Tariff>) -> ApiResult<Json<TariffView>> {
    let access = manager(&state, &user, id).await?;
    day(&from)?;
    price::validate(&tariff).map_err(ApiError::bad_request)?;
    let json = serde_json::to_string(&tariff).map_err(|e| ApiError::internal(e.to_string()))?;
    db::set_tariff(&state.db, id, &from, &json).await?;
    read_colors(&state);
    Ok(Json(view(&state, &access, id).await?))
}

pub async fn delete_tariff(State(state): State<AppState>, user: AuthUser, Path((id, from)): Path<(i64, String)>) -> ApiResult<Json<TariffView>> {
    let access = manager(&state, &user, id).await?;
    if !db::delete_tariff(&state.db, id, &from).await? {
        return Err(ApiError::not_found("no tariff from that day"));
    }
    Ok(Json(view(&state, &access, id).await?))
}

/// The tariffs of an installation as the computations use them (`None`: the home, the first
/// installation of this server; no installation, no tariff).
pub async fn tariffs(state: &AppState, installation_id: Option<i64>) -> ApiResult<Tariffs> {
    let Some(id) = (match installation_id {
        Some(id) => Some(id),
        None => db::home_installation(&state.db).await?,
    }) else {
        return Ok(Tariffs::default());
    };
    let mut list = vec![];
    for v in versions(state, id).await? {
        list.push((day(&v.valid_from)?, v.tariff));
    }
    Ok(Tariffs::new(list))
}

/// The colours announced from `from` to `until`, for the prices of those days.
pub async fn colors(state: &AppState, from: NaiveDate, until: NaiveDate) -> ApiResult<HashMap<NaiveDate, DayColor>> {
    Ok(crate::tempo::colors(&state.db, from, until).await?)
}

#[derive(Deserialize)]
pub struct PriceQuery {
    /// How far ahead the periods go.
    #[serde(default = "default_hours")]
    pub hours: i64,
    /// The periods of the whole local day instead (midnight to midnight), the hours gone included.
    #[serde(default)]
    pub today: bool,
}

/// The start of a local day (the first moment after midnight when the clocks skip it).
fn day_start(day: NaiveDate, tz: chrono_tz::Tz) -> i64 {
    use chrono::TimeZone;
    let midnight = day.and_time(chrono::NaiveTime::MIN);
    tz.from_local_datetime(&midnight).earliest().or_else(|| tz.from_local_datetime(&(midnight + chrono::Duration::hours(1))).earliest()).map_or(0, |t| t.timestamp())
}

fn default_hours() -> i64 {
    24
}

/// The Tempo days, when a tariff follows their colour.
#[derive(Serialize)]
pub struct TempoView {
    pub today: Option<DayColor>,
    /// Announced in the morning (`None` before).
    pub tomorrow: Option<DayColor>,
    /// Red and white days left in the season (1 September to 31 August).
    pub red_left: i64,
    pub white_left: i64,
}

#[derive(Serialize)]
pub struct PriceView {
    pub currency: String,
    /// `None`: no tariff for now.
    pub now: Option<PriceAt>,
    /// From now on, each stretch at one price.
    pub periods: Vec<Period>,
    /// `None`: no tariff follows the colour of the days.
    pub tempo: Option<TempoView>,
}

/// The price of electricity now, and over the next hours.
pub async fn now(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Query(q): Query<PriceQuery>) -> ApiResult<Response> {
    Access::of(&state.db, &user).await?.view(id)?;
    if let Some((node_id, remote_id)) = shared_by_node(&state, id).await? {
        let asked = format!("electricity/{remote_id}/price?hours={}&today={}", q.hours, q.today);
        let v = state.hub.node_accounts(node_id, &asked).await.unwrap_or_else(|| serde_json::json!({ "currency": "EUR", "now": null, "periods": [], "tempo": null }));
        return Ok(Json(v).into_response());
    }
    Ok(Json(price_now(&state, id, &q).await?).into_response())
}

/// The price now and the periods ahead of an installation of this server.
pub(crate) async fn price_now(state: &AppState, id: i64, q: &PriceQuery) -> ApiResult<PriceView> {
    let tz = state.cfg.timezone;
    let tariffs = tariffs(state, Some(id)).await?;
    let now = db::now();
    let today = crate::rollup::local_day(now, tz);
    let start = crate::tempo::season_start(today);
    let known = colors(state, start.min(today - chrono::Days::new(1)), today + chrono::Days::new(8)).await?;
    let color = |d: NaiveDate| known.get(&d).copied();
    let currency = db::contract(&state.db, id).await?.map_or_else(|| "EUR".into(), |c| c.currency);
    let followed = crate::tempo::followed(&versions(state, id).await?.into_iter().map(|v| v.tariff).collect::<Vec<_>>());
    let used = |c: DayColor| known.iter().filter(|(d, k)| **k == c && **d >= start && **d <= today).count() as i64;
    Ok(PriceView {
        currency,
        now: price::price_at(&tariffs, &color, tz, now),
        periods: if q.today {
            price::periods(&tariffs, &color, tz, day_start(today, tz), day_start(today + chrono::Days::new(1), tz))
        } else {
            price::periods(&tariffs, &color, tz, now, now + q.hours.clamp(1, 7 * 24) * 3600)
        },
        tempo: followed.then(|| TempoView {
            today: color(today),
            tomorrow: color(today + chrono::Days::new(1)),
            red_left: (crate::tempo::RED_DAYS - used(DayColor::Red)).max(0),
            white_left: (crate::tempo::WHITE_DAYS - used(DayColor::White)).max(0),
        }),
    })
}
