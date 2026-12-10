//! The MQTT broker of Breezone, for a home that has none: off unless an administrator turns it on
//! in the settings. One user, `breezone`, with a password Breezone draws and keeps encrypted; no
//! anonymous client. Retained messages live on disk (`mqtt-retained`), and on starting the MQTT
//! module also says `<prefix>/status online` so that devices announce themselves again.

use crate::{db, AppState};
use serde::Serialize;
use std::sync::Mutex;

pub const USER: &str = "breezone";
const ON: &str = "mqtt_broker";
const PASSWORD: &str = "mqtt_broker_password";

/// The broker running now.
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

struct Running {
    task: tokio::task::JoinHandle<()>,
    /// Its context once built, to send its clients away when it stops: each one runs in a task of its own.
    #[cfg(feature = "broker")]
    scx: std::sync::Arc<std::sync::OnceLock<rmqtt::context::ServerContext>>,
}

/// The port it listens on (`BREEZONE_MQTT_PORT`, 1883 by default), on every address.
pub fn port() -> u16 {
    std::env::var("BREEZONE_MQTT_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(1883)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Status {
    /// This build has a broker.
    pub available: bool,
    pub on: bool,
    pub running: bool,
    pub port: u16,
    pub user: &'static str,
    pub password: Option<String>,
    /// The address the MQTT module reaches it at, from inside Breezone.
    pub local_host: String,
}

fn running() -> bool {
    RUNNING.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|r| !r.task.is_finished())
}

async fn password(state: &AppState) -> anyhow::Result<String> {
    if let Some(kept) = db::get_setting(&state.db, PASSWORD).await?.and_then(|e| crate::crypto::decrypt(&state.data_key, &e)) {
        return Ok(kept);
    }
    let mut bytes = [0u8; 18];
    rand::fill(&mut bytes[..]);
    let drawn: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    db::set_setting(&state.db, PASSWORD, &crate::crypto::encrypt(&state.data_key, &drawn)).await?;
    Ok(drawn)
}

/// The address the MQTT module reaches it at, from inside Breezone.
fn local_host() -> String {
    format!("127.0.0.1:{}", port())
}

pub async fn status(state: &AppState) -> anyhow::Result<Status> {
    let on = db::get_setting(&state.db, ON).await?.as_deref() == Some("on");
    Ok(Status {
        available: cfg!(feature = "broker"),
        on,
        running: running(),
        port: port(),
        user: USER,
        password: if on { Some(password(state).await?) } else { None },
        local_host: local_host(),
    })
}

/// Turns the broker on or off, and keeps that choice for the next start.
pub async fn set(state: &AppState, on: bool) -> anyhow::Result<Status> {
    if on && !cfg!(feature = "broker") {
        anyhow::bail!("this build of Breezone has no MQTT broker");
    }
    db::set_setting(&state.db, ON, if on { "on" } else { "off" }).await?;
    if on && running() {
        return status(state).await;
    }
    stop().await;
    if on {
        start(&password(state).await?, &state.cfg.data_dir)?;
    }
    status(state).await
}

/// At start: the broker runs again when it was on.
pub async fn resume(state: &AppState) {
    let on = db::get_setting(&state.db, ON).await.ok().flatten().as_deref() == Some("on");
    if !on {
        return;
    }
    match password(state).await.map_err(|e| e.to_string()).and_then(|p| start(&p, &state.cfg.data_dir).map_err(|e| e.to_string())) {
        Ok(()) => tracing::info!("MQTT broker listening on port {}", port()),
        Err(e) => tracing::error!("cannot start the MQTT broker: {e}"),
    }
}

/// Stops it, once its port is free again and its clients are gone.
async fn stop() {
    let Some(running) = RUNNING.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    #[cfg(feature = "wasm")]
    crate::modules::wasm::own_service(port(), false);
    running.task.abort();
    // The listener is dropped with the task, only once it has ended.
    let _ = running.task.await;
    #[cfg(feature = "broker")]
    if let Some(scx) = running.scx.get() {
        let entries: Vec<_> = scx.extends.shared().await.iter().collect();
        for mut entry in entries {
            if let Err(e) = entry.kick(true, true, true).await {
                tracing::debug!("MQTT broker: a client did not leave: {e}");
            }
        }
    }
}

/// The rules of its only user: anything, once the password is right.
#[cfg(feature = "broker")]
fn rules(password: &str) -> String {
    format!("disconnect_if_pub_rejected = true\nrules = [[\"allow\", {{ user = \"{USER}\", password = \"{password}\", superuser = true }}], [\"deny\", \"all\"]]\n")
}

/// Retained messages live on disk: the discovery configs and last values that bridges sent once come back after a restart.
#[cfg(feature = "broker")]
fn retainer(dir: &std::path::Path) -> String {
    let path = dir.to_string_lossy().replace('\\', "/").replace('"', "");
    format!("storage.type = \"sled\"\nstorage.sled.path = \"{path}\"\nstorage.sled.cache_capacity = \"4M\"\nmax_retained_messages = 20000\nmax_payload_size = \"256KB\"\nretained_message_ttl = \"0m\"\n")
}

#[cfg(feature = "broker")]
fn start(password: &str, data_dir: &std::path::Path) -> anyhow::Result<()> {
    use rmqtt::{context::ServerContext, net::Builder, server::MqttServer};
    if !password.chars().all(|c| c.is_ascii_alphanumeric()) {
        anyhow::bail!("the password of the broker is not one Breezone drew");
    }
    let listener =
        Builder::new().name("tcp").laddr(([0, 0, 0, 0], port()).into()).reuseaddr(Some(true)).allow_anonymous(false).bind().map_err(|e| anyhow::anyhow!("port {}: {e}", port()))?;
    let listener = listener.tcp().map_err(|e| anyhow::anyhow!("{e}"))?;
    let rules = rules(password);
    let retainer = retainer(&data_dir.join("mqtt-retained"));
    let built = std::sync::Arc::new(std::sync::OnceLock::new());
    let scx_kept = built.clone();
    let task = tokio::spawn(async move {
        let scx = ServerContext::new().plugins_config_map_add("rmqtt-acl", &rules).plugins_config_map_add("rmqtt-retainer", &retainer).build().await;
        let _ = scx_kept.set(scx.clone());
        if let Err(e) = rmqtt_acl::register(&scx, true, false).await {
            tracing::error!("MQTT broker: its access rules did not load: {e}");
            return;
        }
        if let Err(e) = rmqtt_retainer::register(&scx, true, false).await {
            tracing::warn!("MQTT broker: no retained messages: {e}");
        }
        if let Err(e) = MqttServer::new(scx).listener(listener).build().run().await {
            tracing::error!("MQTT broker stopped: {e}");
        }
    });
    *RUNNING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Running { task, scx: built });
    // The MQTT module reaches it at 127.0.0.1.
    #[cfg(feature = "wasm")]
    crate::modules::wasm::own_service(port(), true);
    Ok(())
}

#[cfg(not(feature = "broker"))]
fn start(_password: &str, _data_dir: &std::path::Path) -> anyhow::Result<()> {
    anyhow::bail!("this build of Breezone has no MQTT broker")
}

#[cfg(all(test, feature = "broker"))]
mod tests {
    use super::*;

    #[test]
    fn its_rules_allow_its_user_only() {
        let rules = rules("abc123");
        assert!(rules.contains("{ user = \"breezone\", password = \"abc123\", superuser = true }"));
        assert!(rules.trim_end().ends_with("[\"deny\", \"all\"]]"));
    }
}
