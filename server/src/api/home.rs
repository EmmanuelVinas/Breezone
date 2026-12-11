//! The home model (ADR 0013): rooms, and devices described by traits. Airzone zones are devices of
//! the trait `climate.zone@1`, recorded automatically with a stable id; the zone routes stay the
//! reference to drive them for now.

use crate::access::Access;
use crate::auth::{AdminUser, AuthUser};
use crate::db::{self, Room};
use crate::devices::{self, ActionInput, DeviceView, ROLES};
use crate::drivers::DriverError;
use crate::error::{ApiError, ApiResult};
use crate::traits::Trait;
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;

/// The catalog of traits: what each kind of device holds and accepts (descriptors, ADR 0012).
pub async fn traits(_user: AuthUser) -> Json<&'static [Trait]> {
    Json(crate::traits::catalog())
}

/// The words of the presentation of traits: kinds of devices, widgets, icons (`contracts/ui.json`).
pub async fn ui(_user: AuthUser) -> Json<&'static crate::traits::Vocabulary> {
    Json(crate::traits::vocabulary())
}

/// A page a module adds to the clients, as its manifest describes it.
#[derive(Debug, serde::Serialize)]
pub struct PageView {
    pub module: String,
    pub id: String,
    pub label: crate::traits::Label,
    pub icon: String,
    pub blocks: &'static [serde_json::Map<String, serde_json::Value>],
}

/// The pages of the modules switched on, those whose devices the user sees (`when.kind`); a driver's
/// once one of its sources is switched on (a table of ambience added), and, for a page without
/// `when`, if the user sees one of its devices.
pub async fn pages(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<PageView>>> {
    let rows = db::list_modules(&state.db).await?;
    let sources = db::list_sources(&state.db).await?;
    let access = Access::of(&state.db, &user).await?;
    let seen = devices::for_user(devices::list(&state).await?, &access);
    let kinds: std::collections::HashSet<&str> = seen.iter().map(|d| devices::type_of(&d.kind, &d.traits)).collect();
    let drivers: std::collections::HashSet<&str> = seen.iter().map(|d| d.source.as_str()).collect();
    let mut out = vec![];
    for m in crate::modules::manifests() {
        if !rows.iter().any(|r| r.id == m.id && r.enabled && r.state == "installed") {
            continue;
        }
        let driver = m.has(crate::modules::manifest::Role::Driver);
        if driver && !sources.iter().any(|s| s.driver == m.id && s.enabled) {
            continue;
        }
        for p in m.pages.iter().filter(|p| page_shown(p.when.as_ref(), driver, &m.id, &kinds, &drivers)) {
            out.push(PageView { module: m.id.clone(), id: p.id.clone(), label: p.label.clone(), icon: p.icon.clone(), blocks: &p.blocks });
        }
    }
    Ok(Json(out))
}

/// Whether the devices a user sees (their kinds, the drivers they come from) open a page.
fn page_shown(
    when: Option<&crate::modules::manifest::PageWhen>,
    driver: bool,
    module: &str,
    kinds: &std::collections::HashSet<&str>,
    drivers: &std::collections::HashSet<&str>,
) -> bool {
    match when {
        Some(w) => kinds.contains(w.kind.as_str()),
        None => !driver || drivers.contains(module),
    }
}

/// The catalog of service contracts (`contracts/services`).
pub async fn services(_user: AuthUser) -> Json<&'static [crate::services::Service]> {
    Json(crate::services::catalog())
}

/// The devices the user can see, each saying whether they may drive it.
pub async fn list_devices(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<DeviceView>>> {
    let access = Access::of(&state.db, &user).await?;
    Ok(Json(devices::for_user(devices::list(&state).await?, &access)))
}

/// A field that may be absent (unchanged), `null` (cleared) or set.
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Ok(Some(Option::deserialize(d)?))
}

/// Only the fields given change.
#[derive(Deserialize)]
pub struct DeviceInput {
    /// Custom name (empty or null: the source's).
    #[serde(default, deserialize_with = "present")]
    pub name: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    pub room_id: Option<Option<i64>>,
    #[serde(default)]
    pub position: Option<i64>,
    /// Energy measures only: "grid" | "grid_backup" | "solar" | "battery" | "consumption" (null: a plain measure).
    #[serde(default, deserialize_with = "present")]
    pub role: Option<Option<String>>,
    /// For "consumption": the device or the room measured.
    #[serde(default, deserialize_with = "present")]
    pub measures_device_id: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present")]
    pub measures_room_id: Option<Option<i64>>,
    /// Its name on the energy page (empty or null: that of what it measures).
    #[serde(default, deserialize_with = "present")]
    pub energy_label: Option<Option<String>>,
    /// Plugs only: what is plugged in (one of `USAGES`, null: nothing said).
    #[serde(default, deserialize_with = "present")]
    pub usage: Option<Option<String>>,
    /// Plugs only: left on by « all off », the scenes and the automations.
    #[serde(default)]
    pub keep_on: Option<bool>,
    /// Plugs only: minutes on before it is switched off (null: never).
    #[serde(default, deserialize_with = "present")]
    pub auto_off: Option<Option<i64>>,
    /// A switch on the home.
    #[serde(default)]
    pub favorite: Option<bool>,
    /// Openings only: left out of « open all » and of the groups (null: as its kind says).
    #[serde(default, deserialize_with = "present")]
    pub apart: Option<Option<bool>>,
}

/// Names a device and puts it in a room: like renaming a zone, it needs the right to edit the zones
/// of its installation.
pub async fn update_device(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(input): Json<DeviceInput>) -> ApiResult<Json<DeviceView>> {
    let device = db::device_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    let access = Access::of(&state.db, &user).await?;
    match device.installation_id {
        Some(i) => access.edit_zones(i)?,
        None if !access.is_admin() => return Err(ApiError::forbidden("administrators only")),
        None => {}
    }
    let room_id = input.room_id.unwrap_or(device.room_id);
    if let Some(room) = room_id {
        db::room_by_id(&state.db, room).await?.ok_or_else(|| ApiError::bad_request("unknown room"))?;
    }
    let name: Option<String> = match &input.name {
        Some(n) => n.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(|n| n.chars().take(60).collect()),
        None => device.name.clone(),
    };
    let role_input = input.role.clone().unwrap_or(device.role.clone());
    let role = role_input.as_deref().filter(|r| !r.is_empty());
    if let Some(r) = role {
        if !ROLES.contains(&r) {
            return Err(ApiError::bad_request(format!("unknown role: {r}")));
        }
        let measures_energy = devices::get(&state, id).await?.is_some_and(|d| d.traits.iter().any(|t| t.starts_with("energy.power@")));
        if !measures_energy {
            return Err(ApiError::bad_request("only an energy measure has a role"));
        }
    }
    // A consumption measures a device or a room; a production may measure a solar inverter (a meter
    // on its line), so that both count once.
    let consumption = role == Some("consumption");
    let solar = role == Some("solar");
    let measured_device = input.measures_device_id.unwrap_or(device.measures_device_id).filter(|_| consumption || solar);
    let measured_room = input.measures_room_id.unwrap_or(device.measures_room_id).filter(|_| consumption);
    if measured_device == Some(id) {
        return Err(ApiError::bad_request("a measure cannot measure itself"));
    }
    if let Some(d) = measured_device {
        let measured = devices::get(&state, d).await?.ok_or_else(|| ApiError::bad_request("unknown device"))?;
        if solar && !measured.has_trait("solar.inverter@1") {
            return Err(ApiError::bad_request("a production measures a solar inverter"));
        }
    }
    if let Some(r) = measured_room {
        db::room_by_id(&state.db, r).await?.ok_or_else(|| ApiError::bad_request("unknown room"))?;
    }
    db::update_device(&state.db, id, name.as_deref(), room_id, input.position.unwrap_or(device.position)).await?;
    // The hardware that keeps names (a Zigbee bridge) takes the new one too, without holding the answer.
    if let (Some(new), Some(source_id)) = (name.clone().filter(|n| Some(n) != device.name.as_ref()), device.source_id) {
        let reference = devices::get(&state, id).await?.and_then(|v| v.reference.as_str().map(str::to_string));
        if let (Some(driver), Some(reference)) = (state.drivers.driver(source_id).await, reference) {
            tokio::spawn(async move {
                match driver.rename(&reference, &new).await {
                    Ok(()) | Err(DriverError::Unsupported(_)) => {}
                    Err(e) => tracing::warn!("{reference} of source {source_id}: the hardware kept its name ({e})"),
                }
            });
        }
    }
    db::set_device_role(&state.db, id, role, measured_device, measured_room).await?;
    if let Some(label) = &input.energy_label {
        let label: Option<String> = label.as_deref().map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(60).collect());
        db::set_energy_label(&state.db, id, label.as_deref()).await?;
    }
    if input.usage.is_some() || input.keep_on.is_some() || input.auto_off.is_some() || input.favorite.is_some() {
        let usage = input.usage.clone().unwrap_or(device.usage.clone()).filter(|u| !u.is_empty());
        let keep_on = input.keep_on.unwrap_or(device.keep_on);
        let auto_off = input.auto_off.unwrap_or(device.auto_off);
        let favorite = input.favorite.unwrap_or(device.favorite);
        if usage.as_deref().is_some_and(|u| !devices::USAGES.contains(&u)) {
            return Err(ApiError::bad_request("unknown usage"));
        }
        if auto_off.is_some_and(|m| !(1..=devices::AUTO_OFF_MAX).contains(&m)) {
            return Err(ApiError::bad_request(format!("auto_off: 1 to {} minutes", devices::AUTO_OFF_MAX)));
        }
        let relay = devices::get(&state, id).await?.is_some_and(|d| d.has_trait("switch.relay@1"));
        if !relay && (usage.is_some() || keep_on || auto_off.is_some()) {
            return Err(ApiError::bad_request("only a plug or a relay has a usage, a lock or a safety stop"));
        }
        db::set_plug_settings(&state.db, id, usage.as_deref(), keep_on, auto_off, favorite).await?;
    }
    if let Some(apart) = input.apart {
        let cover = devices::get(&state, id).await?.is_some_and(|d| d.has_trait("cover.position@1"));
        if !cover {
            return Err(ApiError::bad_request("only an opening is left out of « open all »"));
        }
        db::set_apart(&state.db, id, apart).await?;
    }
    // One grid for the whole home: the one that was becomes what fills its gaps, Linky too.
    if role == Some("grid") {
        db::demote_other_grids(&state.db, id).await?;
        crate::accounts::linky::demote(&state).await?;
    }
    viewed_by(&state, &access, id).await
}

/// The device as this user sees it.
async fn viewed_by(state: &AppState, access: &Access, id: i64) -> ApiResult<Json<DeviceView>> {
    let device = devices::get(state, id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    devices::for_user(vec![device], access).pop().map(Json).ok_or_else(|| ApiError::not_found("device not found"))
}

pub async fn list_rooms(State(state): State<AppState>, _user: AuthUser) -> ApiResult<Json<Vec<Room>>> {
    Ok(Json(db::list_rooms(&state.db).await?))
}

#[derive(Deserialize)]
pub struct RoomInput {
    pub name: String,
    #[serde(default)]
    pub position: i64,
    /// A Lucide name ("sofa"); empty: guessed from the name again. Unchanged when absent.
    #[serde(default)]
    pub icon: Option<String>,
}

/// The icon given, checked: `Some(None)` clears it.
fn room_icon(input: &RoomInput) -> ApiResult<Option<Option<&str>>> {
    match input.icon.as_deref().map(str::trim) {
        None => Ok(None),
        Some("") => Ok(Some(None)),
        Some(i) if i.len() <= 40 && i.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') => Ok(Some(Some(i))),
        Some(_) => Err(ApiError::bad_request("icon: a Lucide name expected")),
    }
}

fn room_name(input: &RoomInput) -> ApiResult<String> {
    let name: String = input.name.trim().chars().take(60).collect();
    if name.is_empty() {
        return Err(ApiError::bad_request(crate::text!("le nom de la pièce est vide", "the room name is empty", "el nombre de la habitación está vacío")));
    }
    Ok(name)
}

pub async fn create_room(State(state): State<AppState>, _admin: AdminUser, Json(input): Json<RoomInput>) -> ApiResult<(StatusCode, Json<Room>)> {
    let icon = room_icon(&input)?;
    let room = db::insert_room(&state.db, &room_name(&input)?, input.position).await?;
    if let Some(icon) = icon {
        db::set_room_icon(&state.db, room.id, icon).await?;
    }
    let room = db::room_by_id(&state.db, room.id).await?.unwrap_or(room);
    Ok((StatusCode::CREATED, Json(room)))
}

pub async fn update_room(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>, Json(input): Json<RoomInput>) -> ApiResult<Json<Room>> {
    let icon = room_icon(&input)?;
    if !db::update_room(&state.db, id, &room_name(&input)?, input.position).await? {
        return Err(ApiError::not_found("room not found"));
    }
    if let Some(icon) = icon {
        db::set_room_icon(&state.db, id, icon).await?;
    }
    db::room_by_id(&state.db, id).await?.map(Json).ok_or_else(|| ApiError::not_found("room not found"))
}

/// Its devices stay, without a room.
pub async fn delete_room(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    if !db::delete_room(&state.db, id).await? {
        return Err(ApiError::not_found("room not found"));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Applies an action of one of the device's traits, whatever its source: the same route drives an
/// Airzone zone (`climate.zone.set`) and a Shelly relay (`switch.relay.set`).
pub async fn act(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(input): Json<ActionInput>) -> ApiResult<Json<DeviceView>> {
    let access = Access::of(&state.db, &user).await?;
    let view = devices::get(&state, id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    match view.installation_id {
        Some(i) => access.view(i)?,
        // Not revealed to whom it was not given.
        None if !access.can_view_module(&devices::module_device(&view)) => return Err(ApiError::not_found("device not found")),
        None => {}
    }
    devices::check_action(&view, &input)?;
    // Adding or removing devices of a network is more than driving them.
    if input.trait_name == "network.mesh" && !access.is_admin() {
        return Err(ApiError::forbidden("administrators only"));
    }
    match view.installation_id {
        Some(inst) => access.control(inst)?,
        // A device of a module: given to the user by itself, its room or its type.
        None => access.control_module(&devices::module_device(&view))?,
    }
    devices::apply(&state, &view, &input, &user.username).await?;
    // A charger driven by hand: the solar surplus no longer undoes it (until it is unplugged).
    if input.trait_name == "ev.charger" && matches!(input.action.as_str(), "start" | "stop" | "set_limit") {
        state.surplus.by_hand(id).await;
        // Stopped by hand: a charge asked now is over too.
        if input.action == "stop" {
            crate::charging::end_now(&state, id).await?;
        }
    }
    // The schedule or the power profiles of its app switched on by hand: the charger is left to its
    // app (Breezone would switch them off again while it drives it).
    let app_on = input.params.get("on").and_then(serde_json::Value::as_bool) == Some(true);
    if input.trait_name == "ev.charger" && matches!(input.action.as_str(), "set_timer" | "set_power_schedule") && app_on {
        crate::charging::end_now(&state, id).await?;
        crate::charging::set(&state, id, crate::charging::Choice { mode: crate::charging::Mode::Free, profile_id: None, solar: None }, None).await?;
    }
    viewed_by(&state, &access, id).await
}

/// The curves a device forecasts (`forecast` of its traits): `{series: {power: [[t, W]…]}}`.
pub async fn forecast(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<Json<serde_json::Value>> {
    let access = Access::of(&state.db, &user).await?;
    let view = devices::get(&state, id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    if view.installation_id.is_some() || !access.can_view_module(&devices::module_device(&view)) {
        return Err(ApiError::not_found("device not found"));
    }
    let (Some(source_id), Some(reference)) = (view.source_id, view.reference.as_str()) else { return Err(ApiError::not_found("device not found")) };
    match state.drivers.forecast(source_id, reference).await {
        Ok(series) => Ok(Json(serde_json::json!({ "series": series }))),
        Err(crate::drivers::DriverError::Unsupported(m)) => Err(ApiError::conflict(m)),
        Err(e) => Err(ApiError::bad_gateway(e.to_string())),
    }
}

/// The last picture of a camera (its last event), for whom sees the camera.
pub async fn picture(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    let access = Access::of(&state.db, &user).await?;
    let view = devices::get(&state, id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    if view.installation_id.is_some() || !access.can_view_module(&devices::module_device(&view)) {
        return Err(ApiError::not_found("device not found"));
    }
    let (Some(source_id), Some(reference)) = (view.source_id, view.reference.as_str()) else { return Err(ApiError::not_found("device not found")) };
    match state.drivers.picture(source_id, reference).await {
        Ok((bytes, kind)) => Ok(([(axum::http::header::CONTENT_TYPE, kind), (axum::http::header::CACHE_CONTROL, "private, no-store")], bytes).into_response()),
        Err(crate::drivers::DriverError::Unsupported(m)) => Err(ApiError::conflict(m)),
        Err(e) => Err(ApiError::bad_gateway(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::manifest::PageWhen;
    use std::collections::HashSet;

    #[test]
    fn a_page_without_condition_needs_a_device_of_its_driver() {
        let none = HashSet::new();
        assert!(page_shown(None, true, "ambiance", &none, &HashSet::from(["ambiance"])), "no speaker needed");
        assert!(!page_shown(None, true, "ambiance", &none, &none), "nothing for a user who does not see the table");
        assert!(!page_shown(None, true, "ambiance", &none, &HashSet::from(["breezone.node"])), "nor for the table of another server");
        assert!(page_shown(None, false, "weather", &none, &none), "a service has no device");
        let when = PageWhen { kind: "speaker".into() };
        assert!(page_shown(Some(&when), true, "x", &HashSet::from(["speaker"]), &none));
        assert!(!page_shown(Some(&when), true, "x", &none, &HashSet::from(["x"])));
    }
}
