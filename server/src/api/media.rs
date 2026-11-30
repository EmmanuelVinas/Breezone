//! Audio files dropped from the browser onto a deck of the table of ambience: kept for a day on
//! the server, and served to the speakers of the local network through a signed link (a speaker
//! has no session). The same for the albums of the folder a module offers (`permissions.folder`
//! of its manifest, set by a variable of the server): listed and served read only. Where the speakers reach Breezone is its address on the local network: found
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

/// What signs the link of a song of the folder of a module.
fn folder_signature(key: &[u8; 32], module: &str, path: &str) -> String {
    let mut h = Sha256::new();
    h.update(key);
    h.update(b"folder:");
    h.update(module.as_bytes());
    h.update(b"/");
    h.update(path.as_bytes());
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

/// What a folder shows: not the hidden files, nor those a NAS keeps for itself (`@eaDir`,
/// `#recycle`).
fn shown(name: &str) -> bool {
    !name.is_empty() && !name.starts_with(['.', '@', '#']) && !name.contains('\\')
}

/// "Jazz/Kind of Blue" as its folders, none hidden nor going up.
fn segments(path: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    parts.iter().all(|s| shown(s)).then_some(parts)
}

/// Every byte but the letters, the digits and `-._~` written %XX: a speaker takes the link as it is.
fn encode(segment: &str) -> String {
    segment.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// "01 - Minor Swing.mp3" → "Minor Swing": the name without its extension nor the number of the
/// track ("01 …", "2. …", "3 - …"), a number of the title kept ("99 Problems", "1984").
fn title_of(name: &str) -> String {
    let stem = name.rsplit_once('.').map(|(t, _)| t).unwrap_or(name).trim();
    let rest = stem.trim_start_matches(|c: char| c.is_ascii_digit());
    let numbered = rest.len() < stem.len() && (stem.starts_with('0') || rest.starts_with(['.', '-', '_']) || rest.starts_with(" - "));
    let title = rest.trim_start_matches([' ', '-', '.', '_']).trim();
    if numbered && !title.is_empty() { title } else { stem }.to_string()
}

fn audio_ext(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    KINDS.iter().find(|(k, _)| *k == ext).map(|(_, mime)| *mime)
}

/// The folder a module offers, as the server sees it: the module installed, its manifest naming a
/// variable of its own, the variable set and the folder there.
async fn folder_root(module: &str) -> Option<std::path::PathBuf> {
    let permissions = &crate::modules::manifest(module)?.permissions;
    if !permissions.folder_ok(module) {
        return None;
    }
    let root = crate::config::module_folder(permissions.folder.as_deref()?)?;
    tokio::fs::canonicalize(root).await.ok().filter(|p| p.is_dir())
}

/// A file or a folder under the root, never out of it (a link going elsewhere neither).
async fn inside(root: &std::path::Path, parts: &[&str]) -> Option<std::path::PathBuf> {
    let path = tokio::fs::canonicalize(parts.iter().fold(root.to_path_buf(), |p, s| p.join(s))).await.ok()?;
    path.starts_with(root).then_some(path)
}

/// The most entries shown of one folder.
const MAX_ENTRIES: usize = 2000;

#[derive(Deserialize)]
pub struct FolderQuery {
    pub module: String,
    /// "Jazz/Kind of Blue", empty for the folder itself.
    #[serde(default)]
    pub path: String,
}

#[derive(Serialize)]
pub struct Track {
    /// Its name in the folder ("01 - Minor Swing.mp3").
    pub name: String,
    pub title: String,
    /// The link the speakers play (none while the address of Breezone on the local network is unknown).
    pub url: Option<String>,
}

#[derive(Serialize)]
pub struct Folder {
    /// A folder is set for the module on the server.
    pub configured: bool,
    pub path: String,
    pub folders: Vec<String>,
    pub tracks: Vec<Track>,
    /// More entries than shown.
    pub truncated: bool,
}

/// The folders and the songs of a folder the module offers.
pub async fn folder(State(state): State<AppState>, _user: AuthUser, Query(q): Query<FolderQuery>) -> ApiResult<Json<Folder>> {
    let empty = |configured| Json(Folder { configured, path: String::new(), folders: vec![], tracks: vec![], truncated: false });
    let Some(root) = folder_root(&q.module).await else { return Ok(empty(false)) };
    let not_found = || ApiError::not_found(crate::text!("Ce dossier n'existe pas", "This folder does not exist", "Esta carpeta no existe"));
    let parts = segments(&q.path).ok_or_else(not_found)?;
    let here = inside(&root, &parts).await.filter(|p| p.is_dir()).ok_or_else(not_found)?;
    let path = parts.join("/");
    let (base, _) = lan_url(&state).await;
    let mut entries = tokio::fs::read_dir(&here).await.map_err(|e| ApiError::internal(e.to_string()))?;
    let (mut folders, mut files, mut truncated) = (vec![], vec![], false);
    while let Ok(Some(e)) = entries.next_entry().await {
        let Some(name) = e.file_name().to_str().filter(|n| shown(n)).map(str::to_string) else { continue };
        if folders.len() + files.len() >= MAX_ENTRIES {
            truncated = true;
            break;
        }
        // Through the links (a folder of the NAS may be one), but not those that leave the root.
        let Some(real) = tokio::fs::canonicalize(e.path()).await.ok().filter(|p| p.starts_with(&root)) else { continue };
        match tokio::fs::metadata(real).await {
            Ok(m) if m.is_dir() => folders.push(name),
            Ok(m) if m.is_file() && audio_ext(&name).is_some() => files.push(name),
            _ => {}
        }
    }
    let order = |a: &String, b: &String| a.to_lowercase().cmp(&b.to_lowercase());
    folders.sort_by(order);
    files.sort_by(order);
    let tracks = files
        .into_iter()
        .map(|name| {
            let file = if path.is_empty() { name.clone() } else { format!("{path}/{name}") };
            let url = base.as_ref().map(|base| {
                let sig = folder_signature(&state.data_key, &q.module, &file);
                let encoded: Vec<String> = file.split('/').map(encode).collect();
                format!("{base}/media/folder/{sig}/{}/{}", q.module, encoded.join("/"))
            });
            Track { title: title_of(&name), name, url }
        })
        .collect();
    Ok(Json(Folder { configured: true, path, folders, tracks, truncated }))
}

/// A song of the folder of a module for a speaker (signed link), with the ranges it asks for.
pub async fn serve_folder(State(state): State<AppState>, Path((sig, module, path)): Path<(String, String, String)>, request: Request) -> Response {
    let Some(parts) = segments(&path) else { return StatusCode::NOT_FOUND.into_response() };
    let path = parts.join("/");
    if folder_signature(&state.data_key, &module, &path) != sig {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(mime) = audio_ext(&path) else { return StatusCode::NOT_FOUND.into_response() };
    let Some(root) = folder_root(&module).await else { return StatusCode::NOT_FOUND.into_response() };
    let Some(file) = inside(&root, &parts).await.filter(|p| p.is_file()) else { return StatusCode::NOT_FOUND.into_response() };
    let served = tower_http::services::ServeFile::new_with_mime(file, &mime.parse().expect("a media type")).oneshot(request).await;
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

    #[test]
    fn songs_of_a_folder_are_named_and_never_out_of_it() {
        assert_eq!(segments("Jazz//Kind of Blue/"), Some(vec!["Jazz", "Kind of Blue"]));
        assert_eq!(segments(""), Some(vec![]));
        for bad in ["../etc", "Jazz/../..", "Jazz/.hidden", "@eaDir", "#recycle/x", "a\\..\\b"] {
            assert_eq!(segments(bad), None, "{bad}");
        }
        assert_eq!(encode("Kind of Blue & Co é"), "Kind%20of%20Blue%20%26%20Co%20%C3%A9");
        assert_eq!(title_of("01 - Minor Swing.mp3"), "Minor Swing");
        assert_eq!(title_of("2.Nuages.flac"), "Nuages");
        assert_eq!(title_of("1984.mp3"), "1984");
        assert_eq!(title_of("99 Problems.mp3"), "99 Problems");
        assert_eq!(title_of("3 - Douce ambiance.ogg"), "Douce ambiance");
        assert_eq!(title_of("Blue Drag.m4a"), "Blue Drag");
        assert_eq!(audio_ext("a.FLAC"), Some("audio/flac"));
        assert_eq!(audio_ext("cover.jpg"), None);
        assert_ne!(folder_signature(&[7; 32], "ambiance", "a.mp3"), folder_signature(&[7; 32], "sonos", "a.mp3"));
        assert_ne!(folder_signature(&[7; 32], "ambiance", "a.mp3"), signature(&[7; 32], "a.mp3"));
    }
}
