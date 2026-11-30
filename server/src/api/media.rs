//! Audio files dropped from the browser onto a deck of the table of ambience: kept for a day on
//! the server, and served to the speakers of the local network through a signed link (a speaker
//! has no session). Where the speakers reach Breezone is its address on the local network: found
//! by itself outside a container, given once by an administrator inside one.

use crate::auth::{AdminUser, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{Duration, SystemTime};
use tokio::io::AsyncWriteExt;
use tower::ServiceExt;

/// Where the speakers reach Breezone (`http://192.168.1.10:8427`), when set by hand.
const LAN_SETTING: &str = "media.lan_url";
/// How long a dropped file is kept.
const KEPT_FOR: Duration = Duration::from_secs(24 * 3600);
/// The largest file taken.
pub const MAX_BYTES: usize = 500 * 1024 * 1024;
/// What a speaker plays.
const KINDS: &[(&str, &str)] = &[("mp3", "audio/mpeg"), ("m4a", "audio/mp4"), ("aac", "audio/aac"), ("flac", "audio/flac"), ("wav", "audio/wav"), ("ogg", "audio/ogg")];

fn dir(state: &AppState) -> std::path::PathBuf {
    state.cfg.data_dir.join("media")
}

/// What signs the link of a file: only Breezone can make it.
fn signature(key: &[u8; 32], file: &str) -> String {
    let mut h = Sha256::new();
    h.update(key);
    h.update(b"media:");
    h.update(file.as_bytes());
    hex::encode(&h.finalize()[..16])
}

/// "http://192.168.1.10:8427", as typed: http, a host, a port maybe, nothing after.
fn valid_lan_url(url: &str) -> Option<String> {
    let rest = url.trim().trim_end_matches('/').strip_prefix("http://")?;
    let ok = !rest.is_empty() && !rest.contains('/') && rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
    ok.then(|| format!("http://{rest}"))
}

/// Where the speakers reach Breezone: the address given, else its own (outside a container only:
/// inside one, its address is the container network's, that no speaker reaches).
async fn lan_url(state: &AppState) -> (Option<String>, bool) {
    if let Ok(Some(set)) = crate::db::get_setting(&state.db, LAN_SETTING).await {
        return (Some(set), false);
    }
    if crate::discovery::in_container() {
        return (None, false);
    }
    (crate::discovery::local_ipv4().map(|ip| format!("http://{ip}:{}", state.cfg.port)), true)
}

/// Forgets the files older than a day.
async fn sweep(state: &AppState) {
    let Ok(mut entries) = tokio::fs::read_dir(dir(state)).await else { return };
    while let Ok(Some(e)) = entries.next_entry().await {
        let old = e.metadata().await.ok().and_then(|m| m.modified().ok()).and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|age| age > KEPT_FOR);
        if old {
            let _ = tokio::fs::remove_file(e.path()).await;
        }
    }
}

#[derive(Serialize)]
pub struct MediaSettings {
    /// Where the speakers reach Breezone (none: to be given).
    pub lan_url: Option<String>,
    /// Found by itself, not given.
    pub guessed: bool,
    pub in_container: bool,
}

pub async fn settings(State(state): State<AppState>, _user: AuthUser) -> Json<MediaSettings> {
    let (lan_url, guessed) = lan_url(&state).await;
    Json(MediaSettings { lan_url, guessed, in_container: crate::discovery::in_container() })
}

#[derive(Deserialize)]
pub struct MediaSettingsInput {
    /// None: found by itself again.
    pub lan_url: Option<String>,
}

/// Keeps where the speakers reach Breezone, once Breezone answers there itself.
pub async fn save_settings(State(state): State<AppState>, _admin: AdminUser, Json(input): Json<MediaSettingsInput>) -> ApiResult<Json<MediaSettings>> {
    match input.lan_url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        None => crate::db::delete_setting(&state.db, LAN_SETTING).await?,
        Some(typed) => {
            let url = valid_lan_url(typed).ok_or_else(|| {
                ApiError::bad_request(crate::text!(
                    "Une adresse comme http://192.168.1.10:8427",
                    "An address such as http://192.168.1.10:8427",
                    "Una dirección como http://192.168.1.10:8427"
                ))
            })?;
            let http = reqwest::Client::builder().timeout(Duration::from_secs(4)).build().map_err(|e| ApiError::internal(e.to_string()))?;
            let answers = http.get(format!("{url}/health")).send().await.is_ok_and(|r| r.status().is_success());
            if !answers {
                return Err(ApiError::bad_request(crate::text!(
                    "Breezone ne répond pas à {0} : vérifiez l'adresse du serveur et son port",
                    "Breezone does not answer at {0}: check the address of the server and its port",
                    "Breezone no responde en {0}: compruebe la dirección del servidor y su puerto",
                    url
                )));
            }
            crate::db::set_setting(&state.db, LAN_SETTING, &url).await?;
        }
    }
    Ok(settings(State(state), _admin.0).await)
}

#[derive(Deserialize)]
pub struct UploadQuery {
    /// Its name on the user's computer ("Minor Swing.mp3").
    pub name: String,
}

#[derive(Serialize)]
pub struct Uploaded {
    /// The link the speakers play.
    pub url: String,
    /// Its name without the extension.
    pub title: String,
}

/// Keeps a file dropped on a deck for a day (written as it comes: never whole in memory).
pub async fn upload(State(state): State<AppState>, _user: AuthUser, Query(q): Query<UploadQuery>, request: Request) -> ApiResult<(StatusCode, Json<Uploaded>)> {
    let (Some(base), _) = lan_url(&state).await else {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            crate::text!(
                "Indiquez d'abord l'adresse de Breezone sur le réseau local : les enceintes y prennent les fichiers",
                "First give the address of Breezone on the local network: the speakers take the files there",
                "Indique primero la dirección de Breezone en la red local: los altavoces toman los archivos allí"
            ),
        )
        .with_detail("code", "lan_url"));
    };
    let ext = q.name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if !KINDS.iter().any(|(k, _)| *k == ext) {
        return Err(ApiError::bad_request(crate::text!(
            "Fichiers audio seulement : MP3, M4A, AAC, FLAC, WAV ou OGG",
            "Audio files only: MP3, M4A, AAC, FLAC, WAV or OGG",
            "Solo archivos de audio: MP3, M4A, AAC, FLAC, WAV u OGG"
        )));
    }
    sweep(&state).await;
    let folder = dir(&state);
    tokio::fs::create_dir_all(&folder).await.map_err(|e| ApiError::internal(e.to_string()))?;
    let mut id = [0u8; 12];
    rand::fill(&mut id[..]);
    let file = format!("{}.{ext}", hex::encode(id));
    let path = folder.join(&file);
    let mut out = tokio::fs::File::create(&path).await.map_err(|e| ApiError::internal(e.to_string()))?;
    let mut stream = request.into_body().into_data_stream();
    let mut written = 0usize;
    while let Some(chunk) = stream.next().await {
        let chunk = match chunk {
            Ok(c) => c,
            Err(e) => {
                let _ = tokio::fs::remove_file(&path).await;
                return Err(ApiError::bad_request(e.to_string()));
            }
        };
        written += chunk.len();
        if written > MAX_BYTES {
            let _ = tokio::fs::remove_file(&path).await;
            return Err(ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, crate::text!("500 Mo au plus", "500 MB at most", "500 MB como máximo")));
        }
        out.write_all(&chunk).await.map_err(|e| ApiError::internal(e.to_string()))?;
    }
    out.flush().await.map_err(|e| ApiError::internal(e.to_string()))?;
    let title = q.name.rsplit_once('.').map(|(t, _)| t).unwrap_or(&q.name).trim().to_string();
    let sig = signature(&state.data_key, &file);
    Ok((StatusCode::CREATED, Json(Uploaded { url: format!("{base}/media/{sig}/{file}"), title })))
}

/// A file for a speaker (no session: the link is signed), with the ranges it asks for.
pub async fn serve(State(state): State<AppState>, Path((sig, file)): Path<(String, String)>, request: Request) -> Response {
    let safe = file.len() <= 40 && file.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') && !file.starts_with('.');
    if !safe || signature(&state.data_key, &file) != sig {
        return StatusCode::NOT_FOUND.into_response();
    }
    let ext = file.rsplit_once('.').map(|(_, e)| e).unwrap_or_default();
    let Some((_, mime)) = KINDS.iter().find(|(k, _)| *k == ext) else { return StatusCode::NOT_FOUND.into_response() };
    let served = tower_http::services::ServeFile::new_with_mime(dir(&state).join(&file), &mime.parse().expect("a media type")).oneshot(request).await;
    match served {
        Ok(r) => r.map(Body::new),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_signed_and_addresses_checked() {
        let key = [7u8; 32];
        let a = signature(&key, "abc.mp3");
        assert_eq!(a.len(), 32);
        assert_ne!(a, signature(&key, "abd.mp3"));
        assert_ne!(a, signature(&[8u8; 32], "abc.mp3"));
        assert_eq!(valid_lan_url(" http://192.168.1.10:8427/ ").as_deref(), Some("http://192.168.1.10:8427"));
        assert_eq!(valid_lan_url("http://nas.local").as_deref(), Some("http://nas.local"));
        for bad in ["https://192.168.1.10", "192.168.1.10:8427", "http://", "http://a/b", "http://a b"] {
            assert_eq!(valid_lan_url(bad), None, "{bad}");
        }
    }
}
