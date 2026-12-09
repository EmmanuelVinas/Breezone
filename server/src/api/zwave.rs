//! Turning Z-Wave on from the settings. zwave-bridge runs in the radio container and waits:
//! Breezone turns its own MQTT broker on and leaves it a request (the controller's port, and how to
//! reach the broker) in a folder they share. The container writes its own configuration, with the
//! keys of the Z-Wave network that Breezone never sees.

use crate::auth::AdminUser;
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

fn folder() -> PathBuf {
    std::env::var_os("BREEZONE_ZWAVE_SETUP").map(PathBuf::from).unwrap_or_else(|| "/radio-setup/zwave".into())
}

/// Where the container reaches Breezone's broker.
fn broker_host() -> String {
    std::env::var("BREEZONE_ZWAVE_MQTT_HOST").unwrap_or_else(|_| "breezone".into())
}

#[derive(Serialize)]
pub struct Setup {
    /// The radio container is there and shares its folder.
    available: bool,
    /// Z-Wave already has a configuration (its own, or a request it took).
    configured: bool,
    /// A request is waiting for the container to take it.
    requested: bool,
}

fn setup() -> Setup {
    let dir = folder();
    Setup { available: dir.join("ready").exists(), configured: dir.join("configured").exists(), requested: dir.join("request").exists() }
}

pub async fn get(_admin: AdminUser, State(_): State<AppState>) -> Json<Setup> {
    Json(setup())
}

#[derive(Deserialize)]
pub struct Request {
    /// The controller: `tcp://host:port` (on the network) or `/dev/…` (a USB stick given to the
    /// radio container).
    serial: String,
}

/// The controller's port as the container takes it; `None` when it is not one.
fn serial(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let fits = typed.len() <= 200 && typed.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '/'));
    let shaped = match typed.strip_prefix("tcp://") {
        Some(rest) => rest.rsplit_once(':').is_some_and(|(host, port)| !host.is_empty() && !host.contains('/') && port.parse::<u16>().is_ok()),
        None => typed.starts_with("/dev/") && !typed.contains(".."),
    };
    (fits && shaped).then(|| typed.to_string())
}

fn request_file(serial: &str, host: &str, port: u16, user: &str, password: &str) -> String {
    format!("SERIAL={serial}\nMQTT_HOST={host}\nMQTT_PORT={port}\nMQTT_USER={user}\nMQTT_PASSWORD={password}\n")
}

pub async fn post(_admin: AdminUser, State(state): State<AppState>, Json(input): Json<Request>) -> ApiResult<Json<Setup>> {
    let dir = folder();
    if !dir.join("ready").exists() {
        return Err(ApiError::conflict("the radio container is not there"));
    }
    if dir.join("configured").exists() {
        return Err(ApiError::conflict("Z-Wave is already configured"));
    }
    let serial = serial(&input.serial).ok_or_else(|| ApiError::bad_request("the controller is tcp://host:port or /dev/…"))?;
    // zwave-bridge talks MQTT: Breezone's broker carries it.
    let broker = crate::broker::set(&state, true).await.map_err(|e| ApiError::conflict(e.to_string()))?;
    let password = broker.password.ok_or_else(|| ApiError::conflict("the MQTT broker has no password"))?;
    let text = request_file(&serial, &broker_host(), broker.port, broker.user, &password);
    // Written apart then renamed: the container never reads half of it.
    let partial = dir.join("request.new");
    std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, dir.join("request"))).map_err(|e| ApiError::conflict(format!("cannot write the request: {e}")))?;
    Ok(Json(setup()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_holds_a_port_and_the_broker() {
        assert_eq!(serial(" tcp://192.168.1.50:6638 ").as_deref(), Some("tcp://192.168.1.50:6638"));
        assert_eq!(serial("/dev/serial/by-id/usb-0658_0200-if00").as_deref(), Some("/dev/serial/by-id/usb-0658_0200-if00"));
        for bad in ["", "192.168.1.50", "tcp://host", "tcp://:6638", "/dev/../etc/passwd", "/dev/tty USB0", "tcp://a:1\nMQTT_HOST=evil", "$(id)"] {
            assert!(serial(bad).is_none(), "{bad:?}");
        }
        let file = request_file("tcp://10.0.0.2:4000", "breezone", 1883, "breezone", "abc123");
        assert_eq!(file, "SERIAL=tcp://10.0.0.2:4000\nMQTT_HOST=breezone\nMQTT_PORT=1883\nMQTT_USER=breezone\nMQTT_PASSWORD=abc123\n");
    }
}
