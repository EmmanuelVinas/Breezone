//! Turning Zigbee on from the settings. zigbee2mqtt-rs runs in the radio container and waits:
//! Breezone leaves it a request (which coordinator) in a folder they share, and the container
//! writes its own configuration, with the key of the Zigbee network that Breezone never sees.

use crate::auth::AdminUser;
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::State;
use axum::Json;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// What network coordinators announce themselves as.
const SERVICES: [&str; 3] = ["_slzb-06._tcp", "_zigstar_gw._tcp", "_zigbee-coordinator._tcp"];

fn folder() -> PathBuf {
    std::env::var_os("BREEZONE_ZIGBEE_SETUP").map(PathBuf::from).unwrap_or_else(|| "/radio-setup/zigbee".into())
}

/// Where Breezone reaches the container.
fn address() -> String {
    std::env::var("BREEZONE_ZIGBEE_HOST").unwrap_or_else(|_| "zigbee:8080".into())
}

/// The port of Zigbee when the radio container is published on this machine (`127.0.0.1:8088`,
/// Breezone on the host network).
pub fn local_port() -> Option<u16> {
    port_on_this_machine(&address())
}

fn port_on_this_machine(address: &str) -> Option<u16> {
    let (host, port) = address.rsplit_once(':')?;
    matches!(host, "127.0.0.1" | "localhost" | "[::1]").then(|| port.parse().ok()).flatten()
}

#[derive(Serialize)]
pub struct Coordinator {
    name: String,
    address: String,
}

#[derive(Serialize)]
pub struct Setup {
    /// The radio container is there and shares its folder.
    available: bool,
    /// It already has a configuration (its own, or a request it took).
    configured: bool,
    host: String,
    /// The token of the request left by Breezone, to add the module with.
    token: Option<String>,
    /// The coordinator's address in the configuration, when it is on the network.
    coordinator: Option<String>,
    /// A new address waits for the container to take it.
    moving: bool,
    coordinators: Vec<Coordinator>,
}

fn token_of(request: &str) -> Option<String> {
    value_of(request, "TOKEN=")
}

fn value_of(file: &str, key: &str) -> Option<String> {
    file.lines().find_map(|l| l.strip_prefix(key)).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

/// An address the container takes: letters, digits, dots, dashes and a port.
fn fits(coordinator: &str) -> bool {
    !coordinator.is_empty() && coordinator.len() <= 253 && !coordinator.starts_with(':') && coordinator.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
}

/// Written apart then renamed: the container never reads half of it.
fn write_whole(dir: &std::path::Path, name: &str, text: &str) -> ApiResult<()> {
    let partial = dir.join(format!("{name}.new"));
    std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, dir.join(name))).map_err(|e| ApiError::conflict(format!("cannot write the request: {e}")))
}

async fn setup(search: bool) -> Setup {
    let dir = folder();
    let available = dir.join("ready").exists();
    let token = std::fs::read_to_string(dir.join("request")).ok().as_deref().and_then(token_of);
    let configured = dir.join("configured").exists();
    let coordinator = std::fs::read_to_string(dir.join("coordinator")).ok().as_deref().and_then(|f| value_of(f, "COORDINATOR="));
    let moving = dir.join("move").exists();
    let coordinators = if search && available && !configured {
        let found = crate::mdns::browse(&SERVICES, Duration::from_secs(3), &[]).await;
        let mut list: Vec<Coordinator> = found.into_iter().map(|s| Coordinator { name: s.name, address: s.ip.to_string() }).collect();
        list.sort_by(|a, b| a.address.cmp(&b.address));
        list.dedup_by(|a, b| a.address == b.address);
        list
    } else {
        vec![]
    };
    Setup { available, configured, host: address(), token, coordinator, moving, coordinators }
}

pub async fn get(_admin: AdminUser, State(_): State<AppState>) -> Json<Setup> {
    Json(setup(true).await)
}

#[derive(Deserialize)]
pub struct Request {
    /// Address of the coordinator, with its port if not 6638.
    coordinator: String,
    #[serde(default)]
    channel: Option<u8>,
}

/// The request as the container reads it; `None` when the address or the channel is not one.
fn request_file(coordinator: &str, channel: u8, token: &str) -> Option<String> {
    let coordinator = coordinator.trim();
    (fits(coordinator) && (11..=26).contains(&channel)).then(|| format!("COORDINATOR={coordinator}\nCHANNEL={channel}\nTOKEN={token}\n"))
}

pub async fn post(_admin: AdminUser, State(_): State<AppState>, Json(input): Json<Request>) -> ApiResult<Json<Setup>> {
    let dir = folder();
    if !dir.join("ready").exists() {
        return Err(ApiError::conflict("the radio container is not there"));
    }
    if dir.join("configured").exists() {
        return Err(ApiError::conflict("Zigbee is already configured"));
    }
    let mut bytes = [0u8; 24];
    rand::fill(&mut bytes[..]);
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    let text = request_file(&input.coordinator, input.channel.unwrap_or(11), &token).ok_or_else(|| ApiError::bad_request("invalid coordinator address or channel"))?;
    write_whole(&dir, "request", &text)?;
    Ok(Json(setup(false).await))
}

#[derive(Deserialize)]
pub struct Move {
    /// New address of the coordinator, with its port if not 6638.
    coordinator: String,
}

/// The coordinator moved (new address, new port): the container rewrites the address alone and
/// starts again, the network and its key unchanged.
pub async fn move_coordinator(_admin: AdminUser, State(_): State<AppState>, Json(input): Json<Move>) -> ApiResult<Json<Setup>> {
    let dir = folder();
    let current = setup(false).await;
    if !current.available || !current.configured {
        return Err(ApiError::conflict("Zigbee is not configured"));
    }
    if current.coordinator.is_none() {
        return Err(ApiError::conflict("the coordinator is not reached through the network"));
    }
    let to = input.coordinator.trim();
    if !fits(to) {
        return Err(ApiError::bad_request("invalid coordinator address"));
    }
    write_whole(&dir, "move", &format!("COORDINATOR={to}\n"))?;
    Ok(Json(setup(false).await))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_holds_nothing_but_an_address() {
        let file = request_file(" 192.168.1.40 ", 20, "abc").unwrap();
        assert_eq!(file, "COORDINATOR=192.168.1.40\nCHANNEL=20\nTOKEN=abc\n");
        assert_eq!(token_of(&file).as_deref(), Some("abc"));
        for bad in ["", "a b", "x\nTOKEN=y", "a'b", "$(id)"] {
            assert!(request_file(bad, 11, "t").is_none(), "{bad:?}");
        }
        assert!(request_file("host", 5, "t").is_none());
        assert!(request_file(":6638", 11, "t").is_none());
    }

    #[test]
    fn the_current_coordinator_is_read_from_its_file() {
        assert_eq!(value_of("COORDINATOR=192.168.1.40:6638\n", "COORDINATOR=").as_deref(), Some("192.168.1.40:6638"));
        // A USB stick: nothing to move.
        assert_eq!(value_of("COORDINATOR=\n", "COORDINATOR="), None);
    }

    #[test]
    fn zigbee_on_this_machine_has_its_port() {
        assert_eq!(port_on_this_machine("127.0.0.1:8088"), Some(8088));
        assert_eq!(port_on_this_machine("localhost:8088"), Some(8088));
        for elsewhere in ["zigbee:8080", "192.168.1.20:8088", "127.0.0.1", "127.0.0.1:x"] {
            assert_eq!(port_on_this_machine(elsewhere), None, "{elsewhere}");
        }
    }
}
