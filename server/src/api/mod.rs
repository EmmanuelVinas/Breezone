//! HTTP API. See `docs/API.md` for the reference.

mod account;
mod agenda;
mod automations;
mod charging;
mod cloud;
mod dashboard;
pub(crate) mod energy;
mod federation;
pub(crate) mod home;
mod hvac;
mod linked;
mod live;
mod mcp;
pub mod media;
mod modules;
mod mqtt;
pub(crate) mod price;
mod routines;
mod schedules;
mod sources;
mod surplus;
mod system;
mod thread;
mod timers;
mod tokens;
mod weather;
mod ws;
mod zigbee;

/// The port of Zigbee published on this machine, if `BREEZONE_ZIGBEE_HOST` says so.
pub fn zigbee_local_port() -> Option<u16> {
    zigbee::local_port()
}

mod zwave;

use crate::AppState;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use serde_json::json;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        // Files dropped on a deck of the table of ambience: for the speakers (signed links) and to send them.
        .route("/media/{sig}/{file}", get(media::serve))
        .route("/media/{sig}/{file}/{name}", get(media::serve_named))
        .route("/media/folder/{sig}/{module}/{*path}", get(media::serve_folder))
        .route("/media/instance", get(media::instance))
        // The live view of a camera, read by its token (see `live`).
        .route("/live/{token}/{file}", get(live::file))
        .route("/api/media/folder", get(media::folder))
        .route("/api/media/profile", get(media::profile))
        .route("/api/media/kicks", get(media::kicks))
        .route("/api/media/boost", get(media::boost))
        .route("/api/media", post(media::upload).layer(axum::extract::DefaultBodyLimit::max(media::MAX_BYTES + 1)))
        .route("/api/media/settings", get(media::settings).put(media::save_settings))
        .route("/api/version", get(version))
        // First start & authentication
        .route("/api/setup", get(account::setup_status).post(account::setup))
        .route("/api/auth/login", post(account::login))
        .route("/api/auth/refresh", post(account::refresh))
        .route("/api/auth/logout", post(account::logout))
        // Current user & devices
        .route("/api/me", get(account::me))
        .route("/api/me/password", put(account::change_password))
        .route("/api/me/language", put(account::change_language))
        .route("/api/me/web-theme", put(account::change_web_theme))
        .route("/api/me/news-seen", put(account::news_seen))
        .route("/api/me/first-steps", put(account::change_first_steps))
        .route("/api/news", get(account::news))
        .route("/api/sessions", get(account::list_sessions))
        .route("/api/sessions/{id}", axum::routing::delete(account::delete_session))
        // Access tokens of a user, for tools (MCP, scripts)
        .route("/api/tokens", get(tokens::list).post(tokens::create))
        .route("/api/tokens/certificate", get(tokens::certificate))
        .route("/api/tokens/{id}", axum::routing::delete(tokens::delete))
        // MCP server (Model Context Protocol) for assistants
        .route("/mcp", post(mcp::handle).get(mcp::no_stream).delete(mcp::no_stream))
        // Users (admin)
        .route("/api/users", get(account::list_users).post(account::create_user))
        .route("/api/users/{id}", put(account::update_user).delete(account::delete_user))
        // Installations & zones
        .route("/api/status", get(hvac::status))
        .route("/api/installations", get(hvac::list_installations).post(hvac::create_installation))
        .route("/api/installations/test", post(hvac::test_installation))
        .route("/api/installations/{id}", get(hvac::get_installation).put(hvac::update_installation).delete(hvac::delete_installation))
        .route("/api/installations/{id}/refresh", post(hvac::refresh_installation))
        .route("/api/installations/{id}/dashboard", get(dashboard::get).put(dashboard::save_mine).delete(dashboard::delete_mine))
        .route("/api/installations/{id}/dashboard/default", put(dashboard::save_default).delete(dashboard::delete_default))
        .route("/api/installations/{id}/cloud", put(hvac::link_cloud))
        .route("/api/installations/{id}/zones/{system_id}/{zone_id}", patch(hvac::control_zone))
        .route("/api/installations/{id}/zones/{system_id}/{zone_id}/meta", put(hvac::update_zone_meta))
        .route("/api/installations/{id}/zones/{system_id}/{zone_id}/history", get(hvac::zone_history))
        .route("/api/installations/{id}/zones/{system_id}/{zone_id}/history/range", get(hvac::zone_range))
        .route("/api/installations/{id}/zones/{system_id}/{zone_id}/daily", get(hvac::zone_daily))
        .route("/api/installations/{id}/trends", get(hvac::trends))
        .route("/api/control/batch", post(hvac::batch))
        .route("/api/discovery/scan", post(hvac::scan))
        .route("/api/discovery/settings", get(hvac::discovery_settings).put(hvac::save_discovery_settings))
        .route("/api/events", get(hvac::events))
        // Airzone Cloud synchronisation (optional)
        .route("/api/cloud", get(cloud::status).put(cloud::connect).delete(cloud::disconnect))
        .route("/api/cloud/sync", post(cloud::sync))
        .route("/api/cloud/installations/{cloud_id}/access", put(cloud::set_access))
        // Federation between Breezone nodes (ADR 0008)
        .route("/api/node", get(federation::get_identity).put(federation::save_identity))
        .route("/api/shares", get(federation::list_shares).post(federation::create_share))
        .route("/api/shares/{id}", put(federation::update_share).delete(federation::delete_share))
        .route("/api/shares/{id}/approve", post(federation::approve_share))
        .route("/api/nodes", get(federation::list_nodes).post(federation::add_node))
        .route("/api/nodes/{id}", put(federation::update_node).delete(federation::delete_node))
        .route("/api/nodes/{id}/refresh", post(federation::refresh_node))
        .route("/api/nodes/{id}/installations", put(federation::set_node_installations))
        .route("/api/nodes/{id}/received", put(federation::set_node_received))
        .route("/api/nodes/{id}/certificate", get(federation::node_certificate).put(federation::trust_node_certificate).delete(federation::untrust_node_certificate))
        .route("/api/federation/pair", post(federation::pair))
        .route("/api/federation/hello", post(federation::hello))
        .route("/api/federation/installations", get(federation::installations))
        .route("/api/federation/installations/{id}/zones/{system_id}/{zone_id}", patch(federation::control))
        .route("/api/federation/installations/{id}/schedules", post(federation::schedule))
        .route("/api/federation/devices/{id}/actions", post(federation::act))
        .route("/api/federation/devices/{id}/picture", get(federation::picture))
        .route("/api/federation/accounts/linky", get(linked::shared_linky))
        .route("/api/federation/accounts/electricity/{id}", get(federation::shared_electricity))
        .route("/api/federation/accounts/electricity/{id}/price", get(federation::shared_price))
        // Routines
        .route("/api/routines", get(routines::list).post(routines::create))
        .route("/api/routines/{id}", get(routines::get).put(routines::update).delete(routines::delete))
        .route("/api/routines/{id}/run", post(routines::run))
        // Automations ("quand… alors…")
        .route("/api/automations", get(automations::list).post(automations::create))
        .route("/api/automations/{id}", get(automations::get).put(automations::update).delete(automations::delete))
        .route("/api/automations/{id}/enabled", put(automations::set_enabled))
        .route("/api/automations/{id}/run", post(automations::run))
        .route("/api/automations/{id}/runs", get(automations::runs))
        .route("/api/automations/unreadable", get(automations::unreadable))
        .route("/api/automations/order", put(automations::order))
        .route("/api/automations/settings", get(automations::settings).put(automations::save_settings))
        .route("/api/automations/notify-test", post(automations::notify_test))
        .route("/api/automations/conditions", get(automations::module_conditions))
        .route("/api/presence", get(automations::presence).put(automations::set_presence))
        // Timers and Airzone routines
        .route("/api/agenda", get(agenda::day))
        .route("/api/timers", get(timers::list).post(timers::create))
        .route("/api/timers/{id}", axum::routing::delete(timers::cancel))
        .route("/api/airzone/routines", get(timers::airzone_routines))
        // Schedules of the Airzone app (Airzone Cloud)
        .route("/api/airzone/schedules", get(schedules::list).post(schedules::create))
        .route("/api/airzone/schedules/sync", post(schedules::sync))
        .route("/api/airzone/schedules/enabled", put(schedules::set_all_enabled))
        .route("/api/airzone/schedules/{cloud_id}/{id}", put(schedules::update).delete(schedules::delete))
        .route("/api/airzone/schedules/{cloud_id}/{id}/enabled", put(schedules::set_enabled))
        // Updates of Breezone itself (issue #40)
        .route("/api/capabilities", get(capabilities))
        .route("/api/traits", get(home::traits))
        .route("/api/ui", get(home::ui))
        .route("/api/ui/pages", get(home::pages))
        .route("/api/services", get(home::services))
        .route("/api/devices", get(home::list_devices))
        .route("/api/devices/{id}", put(home::update_device))
        .route("/api/devices/{id}/actions", post(home::act))
        .route("/api/devices/{id}/picture", get(home::picture))
        .route("/api/devices/{id}/live", post(live::open))
        .route("/api/devices/{id}/forecast", get(home::forecast))
        .route("/api/devices/charted", get(energy::charted))
        .route("/api/devices/{id}/history", get(energy::device_history))
        .route("/api/accounts", get(linked::list))
        .route("/api/accounts/{kind}", put(linked::connect).delete(linked::delete))
        .route("/api/accounts/{kind}/test", post(linked::test))
        .route("/api/accounts/{kind}/enabled", put(linked::set_enabled))
        .route("/api/accounts/{kind}/primary", put(linked::set_primary))
        .route("/api/energy/linky", get(linked::linky))
        .route("/api/energy/linky/read", post(linked::linky_read))
        .route("/api/energy/linky/csv", post(linked::linky_csv).layer(axum::extract::DefaultBodyLimit::max(linked::CSV_MAX_BYTES)))
        .route("/api/energy/live", get(energy::live))
        .route("/api/charging/profiles", get(charging::list_profiles).post(charging::create_profile))
        .route("/api/charging/profiles/{id}", put(charging::update_profile).delete(charging::delete_profile))
        .route("/api/charging/automations", get(charging::automations))
        .route("/api/devices/{id}/charging", get(charging::get))
        .route("/api/devices/{id}/charging/now", post(charging::charge_now).delete(charging::cancel_now))
        .route("/api/devices/{id}/charging/current", put(charging::set_takes_current))
        .route("/api/surplus", get(surplus::get))
        .route("/api/energy/day", get(energy::day))
        .route("/api/energy/days", get(energy::days))
        .route("/api/energy/period", get(energy::period))
        .route("/api/energy/linky/role", axum::routing::put(energy::set_linky_usage))
        .route("/api/energy/range", get(energy::range))
        .route("/api/electricity/offers", get(price::offers))
        .route("/api/installations/{id}/electricity", get(price::get))
        .route("/api/installations/{id}/electricity/contract", axum::routing::put(price::save_contract))
        .route("/api/installations/{id}/electricity/prices/{from}", axum::routing::put(price::save_tariff).delete(price::delete_tariff))
        .route("/api/installations/{id}/electricity/price", get(price::now))
        .route("/api/weather", get(weather::weather))
        .route("/api/weather/history", get(weather::history))
        .route("/api/weather/place", put(weather::set_place))
        .route("/api/drivers", get(sources::drivers))
        .route("/api/modules", get(modules::list).post(modules::install))
        .route("/api/modules/library", get(modules::library))
        .route("/api/modules/repositories", get(modules::repositories).post(modules::add_repository))
        .route("/api/modules/repositories/{id}", axum::routing::patch(modules::set_repository).delete(modules::remove_repository))
        .route("/api/modules/next", get(modules::next))
        .route("/api/modules/upload", post(modules::upload))
        .route("/api/modules/{id}", axum::routing::delete(modules::remove))
        .route("/api/modules/{id}/rollback", post(modules::rollback))
        .route("/api/modules/{id}/log", get(modules::log))
        .route("/api/modules/{id}/pairing", post(sources::pairing))
        .route("/api/sources", get(sources::list).post(sources::create))
        .route("/api/sources/{id}", put(sources::update).delete(sources::delete))
        .route("/api/zigbee/setup", get(zigbee::get).post(zigbee::post))
        .route("/api/zigbee/setup/coordinator", put(zigbee::move_coordinator))
        .route("/api/thread", get(thread::get))
        .route("/api/zwave/setup", get(zwave::get).post(zwave::post))
        .route("/api/mqtt/broker", get(mqtt::get).put(mqtt::put))
        .route("/api/sources/{id}/refresh", post(sources::refresh))
        .route("/api/sources/{id}/locate", post(sources::locate))
        .route("/api/sources/{id}/rooms", post(sources::take_rooms))
        .route("/api/sources/{id}/key", post(sources::unlock))
        .route("/api/sources/{id}/schedules", get(sources::schedules).post(sources::create_schedule))
        .route("/api/sources/{id}/schedules/{schedule_id}", put(sources::update_schedule).delete(sources::delete_schedule))
        .route("/api/sources/{id}/diagnostic", get(sources::diagnostic))
        .route("/api/sources/{id}/twins", get(sources::twins).put(sources::set_twin))
        .route("/api/scenes", get(sources::scenes))
        .route("/api/scenes/{source_id}/{scene}", post(sources::activate_scene))
        .route("/api/discovery/products", post(sources::scan))
        .route("/api/rooms", get(home::list_rooms).post(home::create_room))
        .route("/api/rooms/{id}", put(home::update_room).delete(home::delete_room))
        .route("/api/system/update", get(system::update_status).post(system::install))
        .route("/api/system/update/check", post(system::check))
        .route("/api/system/update/channel", put(system::set_channel))
        .route("/api/system/update/auto", put(system::set_auto))
        .route("/api/system/config", get(system::export_config).post(system::import_config))
        .route("/api/system/incidents", get(system::incidents))
        .route("/api/system/history", get(system::history).put(system::set_history))
        // Live updates
        .route("/api/ws", get(ws::handler))
        // Unknown API routes must not fall back to the web UI.
        .route("/api/{*rest}", axum::routing::any(api_not_found))
        .layer(middleware::from_fn(client_api_guard))
}

/// Version of the HTTP API, raised on breaking changes only: new routes and new fields keep it
/// (clients ignore unknown fields). Policy in `docs/API.md`, "Versions de l'API".
pub const API_VERSION: u32 = 1;
/// Oldest client API version still served. Raise it only when the older API is really dropped.
pub const MIN_CLIENT_API: u32 = 1;
/// Oldest version of the mobile app able to drive this server (its own numbering, not the
/// server's). Raised when the server needs a screen or a behaviour only a newer app has: older apps
/// then ask to be updated, naming this version. A server that updates itself may run ahead of the
/// stores, so this says when the app must follow.
pub const MIN_APP_VERSION: &str = "0.14.0";
/// Header carrying the API version of a client (the mobile app). Clients that do not send it are served.
pub const CLIENT_API_HEADER: &str = "breezone-api";

/// Refuses API calls from clients older than [`MIN_CLIENT_API`] with 426, so the app can ask for an update.
async fn client_api_guard(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let too_old = path.starts_with("/api/")
        && path != "/api/version"
        && request.headers().get(CLIENT_API_HEADER).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u32>().ok()).is_some_and(|v| v < MIN_CLIENT_API);
    if too_old {
        return (
            StatusCode::UPGRADE_REQUIRED,
            Json(json!({
                "error": "this app is too old for this server: update it",
                "api_version": API_VERSION,
                "min_client_api": MIN_CLIENT_API,
            })),
        )
            .into_response();
    }
    next.run(request).await
}

fn versions() -> serde_json::Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "api_version": API_VERSION,
        "min_client_api": MIN_CLIENT_API,
        "min_app_version": MIN_APP_VERSION,
        "caps_rev": crate::capabilities::Capabilities::local().caps_rev,
    })
}

/// What this server knows (ADR 0012): clients activate their screens from it. Its `caps_rev` is
/// in `/api/version`, to notice a change without reading this again.
async fn capabilities(_user: crate::auth::AuthUser) -> Json<crate::capabilities::Capabilities> {
    Json(crate::capabilities::Capabilities::local())
}

async fn health() -> impl IntoResponse {
    let mut body = versions();
    body["status"] = json!("ok");
    Json(body)
}

async fn version() -> impl IntoResponse {
    let mut body = versions();
    body["name"] = json!("Breezone");
    Json(body)
}

/// Hours of history shown when the query does not say.
pub(crate) fn default_hours() -> i64 {
    24
}

async fn api_not_found() -> impl IntoResponse {
    (StatusCode::NOT_FOUND, Json(json!({ "error": "not found" })))
}
