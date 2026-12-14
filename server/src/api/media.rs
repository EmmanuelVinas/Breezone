//! Audio files dropped from the browser onto a deck of the table of ambience: kept for a day on
//! the server, and served through a signed link (`/media/…`: a speaker has no session). The same
//! for the albums of the folder a module offers (`permissions.folder` of its manifest, set by a
//! variable of the server): listed and served read only. The links are paths of this server, which
//! a browser plays as they are; a module that hands one to a device of the local network makes it
//! an address there with `host::lan_url` (`lan_address`): Breezone's own on the local network,
//! found by itself outside a container, given once by an administrator inside one.

use crate::auth::{AdminUser, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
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
/// What a speaker plays: songs, and videos (the browser shows their picture behind the ambience
/// table, the others play their sound).
const KINDS: &[(&str, &str)] = &[
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("aac", "audio/aac"),
    ("flac", "audio/flac"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("mp4", "video/mp4"),
    ("m4v", "video/mp4"),
    ("mov", "video/quicktime"),
    ("webm", "video/webm"),
];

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

/// Where the speakers reach Breezone, found by itself inside a container (from the address the
/// browser opened it at, checked).
const FOUND_SETTING: &str = "media.lan_url_found";

/// What this process answers at `/media/instance`: tells Breezone it reached itself, not another
/// server of the network.
static INSTANCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let mut id = [0u8; 16];
    rand::fill(&mut id[..]);
    hex::encode(id)
});

pub async fn instance() -> String {
    INSTANCE.clone()
}

/// Breezone answers at `url` itself.
async fn answers_as_itself(url: &str) -> bool {
    let Ok(http) = reqwest::Client::builder().timeout(Duration::from_secs(3)).build() else { return false };
    match http.get(format!("{url}/media/instance")).send().await {
        Ok(r) if r.status().is_success() => r.text().await.is_ok_and(|t| t == *INSTANCE),
        _ => false,
    }
}

/// Where the speakers reach Breezone, by order: the address given; its own outside a container;
/// inside one, its own when the container is on the network of the server (`network_mode: host`:
/// its address is then on the network of the hardware already added), else the address the
/// browser opened it at, found earlier. The second value: found by itself.
async fn lan_url(state: &AppState) -> (Option<String>, bool) {
    if let Ok(Some(set)) = crate::db::get_setting(&state.db, LAN_SETTING).await {
        return (Some(set), false);
    }
    let own = crate::discovery::local_ipv4();
    if !crate::discovery::in_container() {
        return (own.map(|ip| format!("http://{ip}:{}", state.cfg.port)), true);
    }
    if let (Some(ip), Some(subnet)) = (own, crate::discovery::known_subnet(&state.db).await) {
        if in_subnet(ip, &subnet) {
            return (Some(format!("http://{ip}:{}", state.cfg.port)), true);
        }
    }
    (crate::db::get_setting(&state.db, FOUND_SETTING).await.ok().flatten(), true)
}

/// The address at which a device of the local network reaches what this server serves at `path`
/// (`/media/…`), for the modules (`host::lan_url`): the reason in English when it cannot be told.
pub async fn lan_address(state: &AppState, path: &str) -> Result<String, String> {
    if !path.starts_with("/media/") || path.contains(char::is_whitespace) {
        return Err(format!("{path}: not a path of what Breezone serves (/media/…)"));
    }
    match lan_url(state).await {
        (Some(base), _) => Ok(format!("{base}{path}")),
        (None, _) => Err("the address of Breezone on the local network is unknown: give it in Settings › Servers".into()),
    }
}

/// "192.168.1.20" in "192.168.1.0/24".
fn in_subnet(ip: std::net::Ipv4Addr, subnet: &str) -> bool {
    crate::discovery::hosts_in(subnet).is_ok_and(|hosts| hosts.contains(&ip))
}

/// The address the browser opened Breezone at, when it is one of the local network
/// (`192.168.1.20:8427`): the one the speakers reach too, the port published included.
fn browser_lan_url(headers: &HeaderMap) -> Option<String> {
    let host = headers.get(axum::http::header::HOST)?.to_str().ok()?.trim();
    let ip: std::net::Ipv4Addr = host.split(':').next()?.parse().ok()?;
    (ip.is_private() && !ip.is_loopback()).then(|| format!("http://{host}")).and_then(|u| valid_lan_url(&u))
}

/// Inside a container, keeps the address the browser opened Breezone at once Breezone answers
/// there itself, while none is given nor found otherwise (or the one found changed).
async fn learn(state: &AppState, headers: &HeaderMap) {
    if !crate::discovery::in_container() || crate::db::get_setting(&state.db, LAN_SETTING).await.ok().flatten().is_some() {
        return;
    }
    let Some(seen) = browser_lan_url(headers) else { return };
    let (known, _) = lan_url(state).await;
    if known.as_deref() == Some(seen.as_str()) {
        return;
    }
    // An address where Breezone did not answer is tried again ten minutes later only: a container
    // may not reach the address published on its server.
    static FAILED: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);
    let recent = |f: &Option<(String, std::time::Instant)>| f.as_ref().is_some_and(|(u, at)| *u == seen && at.elapsed() < Duration::from_secs(600));
    if recent(&FAILED.lock().unwrap_or_else(|e| e.into_inner())) {
        return;
    }
    if answers_as_itself(&seen).await {
        let _ = crate::db::set_setting(&state.db, FOUND_SETTING, &seen).await;
    } else {
        *FAILED.lock().unwrap_or_else(|e| e.into_inner()) = Some((seen, std::time::Instant::now()));
    }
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

async fn current(state: &AppState) -> MediaSettings {
    let (lan_url, guessed) = lan_url(state).await;
    MediaSettings { lan_url, guessed, in_container: crate::discovery::in_container() }
}

pub async fn settings(State(state): State<AppState>, _user: AuthUser, headers: HeaderMap) -> Json<MediaSettings> {
    learn(&state, &headers).await;
    Json(current(&state).await)
}

#[derive(Deserialize)]
pub struct MediaSettingsInput {
    /// None: found by itself again.
    pub lan_url: Option<String>,
}

/// Keeps where the speakers reach Breezone, once Breezone answers there itself.
pub async fn save_settings(State(state): State<AppState>, _admin: AdminUser, Json(input): Json<MediaSettingsInput>) -> ApiResult<Json<MediaSettings>> {
    match input.lan_url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        None => {
            crate::db::delete_setting(&state.db, LAN_SETTING).await?;
            crate::db::delete_setting(&state.db, FOUND_SETTING).await?;
        }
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
    Ok(Json(current(&state).await))
}

#[derive(Deserialize)]
pub struct UploadQuery {
    /// Its name on the user's computer ("Minor Swing.mp3").
    pub name: String,
}

#[derive(Serialize)]
pub struct Uploaded {
    /// Its signed path on this server (`/media/…`).
    pub url: String,
    /// Its name without the extension.
    pub title: String,
}

/// Keeps a file dropped on a deck for a day (written as it comes: never whole in memory).
pub async fn upload(State(state): State<AppState>, _user: AuthUser, Query(q): Query<UploadQuery>, request: Request) -> ApiResult<(StatusCode, Json<Uploaded>)> {
    learn(&state, request.headers()).await;
    let ext = q.name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if !KINDS.iter().any(|(k, _)| *k == ext) {
        return Err(ApiError::bad_request(crate::text!(
            "Fichiers audio ou vidéo seulement : MP3, M4A, AAC, FLAC, WAV, OGG, MP4, M4V, MOV ou WEBM",
            "Audio or video files only: MP3, M4A, AAC, FLAC, WAV, OGG, MP4, M4V, MOV or WEBM",
            "Solo archivos de audio o vídeo: MP3, M4A, AAC, FLAC, WAV, OGG, MP4, M4V, MOV o WEBM"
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
    // Its name at the end of the link: what a speaker shows until it has read the tags of the file.
    let shown = if title.is_empty() { String::new() } else { format!("/{}.{ext}", encode(&title)) };
    Ok((StatusCode::CREATED, Json(Uploaded { url: format!("/media/{sig}/{file}{shown}"), title })))
}

/// The same with the name of the file after it (`/media/{sig}/{file}/Minor%20Swing.mp3`): only
/// shown by the speakers, the signed file is the one served.
pub async fn serve_named(state: State<AppState>, Path((sig, file, _name)): Path<(String, String, String)>, request: Request) -> Response {
    serve(state, Path((sig, file)), request).await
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

/// The media type of a file a speaker plays (a song or a video), from its name.
fn media_ext(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    KINDS.iter().find(|(k, _)| *k == ext).map(|(_, mime)| *mime)
}

/// The folder a module offers, as the server sees it: none when the module is not installed, its
/// manifest names no variable of its own or the variable is not set; else the folder, or what is
/// set when no folder is there.
async fn folder_root(module: &str) -> Option<Result<std::path::PathBuf, std::path::PathBuf>> {
    let permissions = &crate::modules::manifest(module)?.permissions;
    if !permissions.folder_ok(module) {
        return None;
    }
    let set = crate::config::module_folder(permissions.folder.as_deref()?)?;
    Some(tokio::fs::canonicalize(&set).await.ok().filter(|p| p.is_dir()).ok_or(set))
}

/// Why a folder set is not shown, for the person who set it.
fn folder_problem(set: &std::path::Path, error: Option<&std::io::Error>) -> String {
    let at = set.display().to_string();
    let text = match error {
        Some(e) if e.kind() == std::io::ErrorKind::PermissionDenied && crate::discovery::in_container() => crate::text!(
            "Breezone ne peut pas lire {0} : le conteneur tourne sous l'utilisateur 10001, qui doit avoir le droit de lecture sur le dossier (sur un NAS, la lecture pour « Tout le monde » dans les autorisations du dossier partagé)",
            "Breezone cannot read {0}: the container runs as user 10001, which needs read access to the folder (on a NAS, read access for « Everyone » in the permissions of the shared folder)",
            "Breezone no puede leer {0}: el contenedor funciona con el usuario 10001, que necesita permiso de lectura en la carpeta (en un NAS, la lectura para « Todos » en los permisos de la carpeta compartida)",
            at
        ),
        Some(e) if e.kind() == std::io::ErrorKind::PermissionDenied => crate::text!(
            "Breezone ne peut pas lire {0} : le compte qui le lance doit avoir le droit de lecture sur le dossier",
            "Breezone cannot read {0}: the account running it needs read access to the folder",
            "Breezone no puede leer {0}: la cuenta que lo ejecuta necesita permiso de lectura en la carpeta",
            at
        ),
        Some(e) => crate::text!("Breezone ne peut pas lire {0} : {1}", "Breezone cannot read {0}: {1}", "Breezone no puede leer {0}: {1}", at, e.to_string()),
        None if crate::discovery::in_container() => crate::text!(
            "Aucun dossier {0} dans le conteneur : montez le dossier de musique (volumes) et donnez son chemin dans le conteneur",
            "No folder {0} in the container: mount the music folder (volumes) and give its path inside the container",
            "Ninguna carpeta {0} en el contenedor: monte la carpeta de música (volumes) e indique su ruta dentro del contenedor",
            at
        ),
        None => crate::text!("Aucun dossier {0} sur le serveur", "No folder {0} on the server", "Ninguna carpeta {0} en el servidor", at),
    };
    text.current()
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
    /// Its signed path on this server (`/media/folder/…`).
    pub url: String,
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
    /// Why the folder set cannot be shown (missing, not readable), for the person who set it.
    pub problem: Option<String>,
}

/// The folders and the songs of a folder the module offers.
pub async fn folder(State(state): State<AppState>, _user: AuthUser, headers: HeaderMap, Query(q): Query<FolderQuery>) -> ApiResult<Json<Folder>> {
    let empty = |configured, problem| Json(Folder { configured, path: String::new(), folders: vec![], tracks: vec![], truncated: false, problem });
    let root = match folder_root(&q.module).await {
        None => return Ok(empty(false, None)),
        Some(Err(set)) => return Ok(empty(true, Some(folder_problem(&set, None)))),
        Some(Ok(root)) => root,
    };
    let not_found = || ApiError::not_found(crate::text!("Ce dossier n'existe pas", "This folder does not exist", "Esta carpeta no existe"));
    let parts = segments(&q.path).ok_or_else(not_found)?;
    let here = inside(&root, &parts).await.filter(|p| p.is_dir()).ok_or_else(not_found)?;
    let path = parts.join("/");
    learn(&state, &headers).await;
    let mut entries = match tokio::fs::read_dir(&here).await {
        Ok(entries) => entries,
        Err(e) => return Ok(Json(Folder { path, ..empty(true, Some(folder_problem(&here, Some(&e)))).0 })),
    };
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
            Ok(m) if m.is_file() && media_ext(&name).is_some() => files.push(name),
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
            let sig = folder_signature(&state.data_key, &q.module, &file);
            let encoded: Vec<String> = file.split('/').map(encode).collect();
            let url = format!("/media/folder/{sig}/{}/{}", q.module, encoded.join("/"));
            Track { title: title_of(&name), name, url }
        })
        .collect();
    Ok(Json(Folder { configured: true, path, folders, tracks, truncated, problem: None }))
}

#[derive(Deserialize)]
pub struct ProfileQuery {
    /// The link of a song, as a speaker plays it (`track_url` of a `media.player`).
    pub url: String,
}

/// How loud a song this server serves is along its length: ten values a second, 0 to 255 (what the
/// web draws the lights of the « Ambience » page from). `202` while it is worked out, the first
/// time; `404` for a link of anything else.
pub async fn profile(State(state): State<AppState>, _user: AuthUser, Query(q): Query<ProfileQuery>) -> Response {
    match crate::media_profile::of_song(&state, &q.url).await {
        Ok(Some(bytes)) => ([(axum::http::header::CONTENT_TYPE, "application/octet-stream"), (axum::http::header::CACHE_CONTROL, "private, max-age=86400")], bytes).into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Where the kicks of a song this server serves are (when its lows hit): milliseconds from its start,
/// in order (what the web lights the spots of the « Ambience » page on). `202` while it is worked
/// out, the first time; `404` for a link of anything else.
pub async fn kicks(State(state): State<AppState>, _user: AuthUser, Query(q): Query<ProfileQuery>) -> Response {
    match crate::media_profile::kicks_of_song(&state, &q.url).await {
        Ok(Some(kicks)) => ([(axum::http::header::CACHE_CONTROL, "private, max-age=86400")], Json(kicks)).into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// How much a song this server serves is raised as it plays (dB, 0 for most: see
/// [`crate::media_profile::boost`]): 202 while it is worked out.
pub async fn boost(State(state): State<AppState>, _user: AuthUser, Query(q): Query<ProfileQuery>) -> Response {
    match crate::media_profile::boost_of_song(&state, &q.url).await {
        Ok(Some(db)) => ([(axum::http::header::CACHE_CONTROL, "private, max-age=86400")], Json((db * 10.0).round() / 10.0)).into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// `%XX` back to bytes (a segment of a link written by [`encode`]).
fn decode(segment: &str) -> Option<String> {
    let b = segment.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The file behind a link this server signed for a speaker (a file dropped, or a song of a
/// module's folder), whatever the address it was given with: none for any other link.
pub async fn local_file(state: &AppState, url: &str) -> Option<std::path::PathBuf> {
    let path = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let path = &path[path.find("/media/")? + "/media/".len()..];
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let parts: Vec<String> = path.split('/').map(decode).collect::<Option<_>>()?;
    match parts.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["folder", sig, module, rest @ ..] if !rest.is_empty() => {
            let inner: Vec<&str> = rest.to_vec();
            let joined = segments(&inner.join("/"))?.join("/");
            if folder_signature(&state.data_key, module, &joined) != *sig || media_ext(&joined).is_none() {
                return None;
            }
            let Some(Ok(root)) = folder_root(module).await else { return None };
            inside(&root, &segments(&joined)?).await.filter(|p| p.is_file())
        }
        [sig, file] | [sig, file, _] => {
            let safe = file.len() <= 40 && file.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') && !file.starts_with('.');
            (safe && signature(&state.data_key, file) == *sig).then(|| dir(state).join(file)).filter(|p| p.is_file())
        }
        _ => None,
    }
}

/// A song of the folder of a module for a speaker (signed link), with the ranges it asks for.
pub async fn serve_folder(State(state): State<AppState>, Path((sig, module, path)): Path<(String, String, String)>, request: Request) -> Response {
    let Some(parts) = segments(&path) else { return StatusCode::NOT_FOUND.into_response() };
    let path = parts.join("/");
    if folder_signature(&state.data_key, &module, &path) != sig {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(mime) = media_ext(&path) else { return StatusCode::NOT_FOUND.into_response() };
    let Some(Ok(root)) = folder_root(&module).await else { return StatusCode::NOT_FOUND.into_response() };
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
    fn the_address_the_browser_opened_is_kept_on_the_local_network_only() {
        let host = |h: &str| {
            let mut m = HeaderMap::new();
            m.insert(axum::http::header::HOST, h.parse().unwrap());
            browser_lan_url(&m)
        };
        assert_eq!(host("192.168.1.20:8427").as_deref(), Some("http://192.168.1.20:8427"));
        assert_eq!(host("10.0.0.5").as_deref(), Some("http://10.0.0.5"));
        for other in ["breezone.example.com", "127.0.0.1:8427", "82.64.1.2:8427", "nas.local:8427"] {
            assert_eq!(host(other), None, "{other}");
        }
        assert!(in_subnet("192.168.1.20".parse().unwrap(), "192.168.1.0/24"));
        assert!(!in_subnet("172.17.0.2".parse().unwrap(), "192.168.1.0/24"));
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
        assert_eq!(media_ext("a.FLAC"), Some("audio/flac"));
        assert_eq!(media_ext("cover.jpg"), None);
        assert_eq!(media_ext("Launch.MP4"), Some("video/mp4"), "a video plays too");
        assert_ne!(folder_signature(&[7; 32], "ambiance", "a.mp3"), folder_signature(&[7; 32], "sonos", "a.mp3"));
        assert_ne!(folder_signature(&[7; 32], "ambiance", "a.mp3"), signature(&[7; 32], "a.mp3"));
    }
}
