//! Timers ("minuteries") and the routines of the Airzone app.

use crate::access::Access;
use crate::auth::AuthUser;
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::routines::{self, DeviceScopes, Scope};
use crate::timers::{self, Target, TimerInput, TimerView};
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

/// What a timer on a device or a scene needs the right to drive: the device, or everything the
/// scene drives (`None` for the zones, checked by installation).
async fn scopes(state: &AppState, target: &Target, devices: &DeviceScopes) -> ApiResult<Option<Vec<Scope>>> {
    Ok(match target {
        Target::Device { device_id, .. } => Some(vec![devices.device(*device_id)]),
        Target::Scene { routine_id } => Some(match db::routine_by_id(&state.db, *routine_id).await? {
            Some(row) => devices.of(&routines::to_view(&row).actions),
            None => vec![Scope::Gone],
        }),
        _ => None,
    })
}

fn on_devices(target: &Target) -> bool {
    matches!(target, Target::Device { .. } | Target::Scene { .. })
}

/// A group of devices, as an access to it is judged (a grant on all devices, the type or the room).
fn group(target: &Target) -> Option<crate::access::ModuleDevice> {
    match target {
        Target::Devices { device_type, room_id, .. } => Some(super::automations::group_scope((device_type, *room_id))),
        _ => None,
    }
}

async fn control(state: &AppState, access: &Access, target: &Target) -> ApiResult<()> {
    if let Some(g) = group(target) {
        return access.control_module(&g);
    }
    if !on_devices(target) {
        return access.control_target(target);
    }
    let devices = DeviceScopes::load(state).await?;
    access.control_scopes(&scopes(state, target, &devices).await?.unwrap_or_default())
}

/// The pending timers a user sees.
pub(super) async fn visible(state: &AppState, access: &Access) -> ApiResult<Vec<TimerView>> {
    let all = timers::list(&state.db).await?;
    let devices = match all.iter().any(|t| on_devices(&t.target)) {
        true => DeviceScopes::load(state).await?,
        false => DeviceScopes::empty(),
    };
    let mut out = Vec::with_capacity(all.len());
    for t in all {
        let sees = match (group(&t.target), scopes(state, &t.target, &devices).await?) {
            (Some(g), _) => access.can_view_module(&g),
            (None, scopes) => match scopes {
                Some(s) => access.sees_scopes(&s),
                None => access.sees_target(&t.target),
            },
        };
        if sees {
            out.push(t);
        }
    }
    Ok(out)
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<TimerView>>> {
    let access = Access::of(&state.db, &user).await?;
    Ok(Json(visible(&state, &access).await?))
}

pub async fn create(State(state): State<AppState>, user: AuthUser, Json(input): Json<TimerInput>) -> ApiResult<(StatusCode, Json<TimerView>)> {
    let access = Access::of(&state.db, &user).await?;
    control(&state, &access, &input.target).await?;
    Ok((StatusCode::CREATED, Json(timers::create(&state, &input, &user.username).await?)))
}

pub async fn cancel(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let timer = timers::list(&state.db).await?.into_iter().find(|t| t.id == id).ok_or_else(|| ApiError::not_found("minuterie introuvable"))?;
    let access = Access::of(&state.db, &user).await?;
    control(&state, &access, &timer.target).await?;
    timers::cancel(&state.hub, &state.db, id, &user.username).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Routines of the Airzone app, as read at the last synchronisation (names and raw data).
pub async fn airzone_routines(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    let access = Access::of(&state.db, &user).await?;
    // Airzone installation → Breezone installation (to apply the user's access).
    let linked: std::collections::HashMap<String, i64> = db::list_installations(&state.db).await?.into_iter().filter_map(|i| i.cloud_id.map(|c| (c, i.id))).collect();
    let names: std::collections::HashMap<String, String> = db::list_cloud_installations(&state.db).await?.into_iter().map(|r| (r.cloud_id, r.name)).collect();
    let mut out = vec![];
    for (cloud_id, data) in db::list_airzone_routines(&state.db).await? {
        if !access.is_admin() && !linked.get(&cloud_id).is_some_and(|id| access.can_view(*id)) {
            continue;
        }
        let v: Value = serde_json::from_str(&data).unwrap_or_default();
        let list = v["data"]["routines"].as_array().or_else(|| v["routines"].as_array()).or_else(|| v["data"].as_array()).or_else(|| v.as_array()).cloned().unwrap_or_default();
        for r in list {
            out.push(json!({
                "cloud_id": cloud_id,
                "installation": names.get(&cloud_id).cloned().unwrap_or_else(|| cloud_id.clone()),
                "id": r["_id"].as_str().or_else(|| r["id"].as_str()),
                "name": r["name"].as_str().unwrap_or("Routine"),
                "enabled": r["enabled"].as_bool().or_else(|| r["active"].as_bool()),
                "raw": r,
            }));
        }
    }
    Ok(Json(json!(out)))
}
