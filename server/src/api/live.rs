//! The live view of a camera (see `live`): opened with the rights of the device, then read by its
//! token, without a session (the players of the browsers and of the phones ask the playlist and
//! the segments by themselves).

use crate::access::Access;
use crate::auth::AuthUser;
use crate::devices;
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::Value;

/// Where the stream of a camera is: the `stream_url` of its source, with its `username` and the
/// `password` of its secret (the generic camera's form); else what its module says of it now (a
/// camera of a service, whose address changes).
async fn source_of(state: &AppState, source_id: i64, reference: Option<&str>) -> ApiResult<Option<crate::live::Source>> {
    let Some(source) = crate::db::source_by_id(&state.db, source_id).await? else { return Ok(None) };
    let config: Value = serde_json::from_str(&source.config).unwrap_or_default();
    let Some(url) = config["stream_url"].as_str().map(str::trim).filter(|u| !u.is_empty()) else {
        let (Some(driver), Some(reference)) = (state.drivers.driver(source_id).await, reference) else { return Ok(None) };
        return match driver.live_stream(reference).await {
            Ok(s) => Ok(s["url"].as_str().map(|url| crate::live::Source {
                url: url.to_string(),
                username: s["username"].as_str().unwrap_or_default().to_string(),
                password: s["password"].as_str().unwrap_or_default().to_string(),
            })),
            Err(crate::drivers::DriverError::Unsupported(_)) => Ok(None),
            Err(e) => {
                tracing::info!("live view of source {source_id}: {e}");
                Err(ApiError::new(
                    StatusCode::BAD_GATEWAY,
                    crate::text!("la caméra ne peut pas filmer en direct maintenant", "the camera cannot stream live now", "la cámara no puede emitir en directo ahora"),
                )
                .with_detail("code", "unreachable"))
            }
        };
    };
    let secret: Value = source.secret.as_deref().and_then(|s| crate::crypto::decrypt(&state.data_key, s)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    Ok(Some(crate::live::Source {
        url: url.to_string(),
        username: config["username"].as_str().map(str::trim).unwrap_or_default().to_string(),
        password: secret["password"].as_str().unwrap_or_default().to_string(),
    }))
}

/// Opens the live view of a camera (or joins it): the link of its playlist, once the first
/// seconds are there.
pub async fn open(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<Json<crate::live::Opened>> {
    let access = Access::of(&state.db, &user).await?;
    let view = devices::get(&state, id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    if view.installation_id.is_some() || !access.can_view_module(&devices::module_device(&view)) {
        return Err(ApiError::not_found("device not found"));
    }
    let Some(source) = (match view.source_id {
        Some(s) => source_of(&state, s, view.reference.as_str()).await?,
        None => None,
    }) else {
        return Err(ApiError::conflict(crate::text!("cette caméra n'a pas d'URL de flux", "this camera has no stream URL", "esta cámara no tiene URL de flujo")));
    };
    state.live.open(id, source).await.map(Json).map_err(|f| {
        let text = match &f {
            crate::live::Failure::Refused => crate::text!(
                "la caméra refuse le nom d'utilisateur ou le mot de passe",
                "the camera refuses the user name or the password",
                "la cámara rechaza el usuario o la contraseña"
            ),
            crate::live::Failure::NoVideo => crate::text!("le flux n'a pas de vidéo", "the stream has no video", "el flujo no tiene vídeo"),
            crate::live::Failure::Codec(c) => crate::text!(
                "le flux est en {0} : Breezone sait lire le H.264 et le H.265",
                "the stream is in {0}: Breezone reads H.264 and H.265",
                "el flujo está en {0}: Breezone lee H.264 y H.265",
                c.clone()
            ),
            crate::live::Failure::Unreachable(_) => crate::text!("la caméra ne répond pas", "the camera does not answer", "la cámara no responde"),
        };
        let code = match &f {
            crate::live::Failure::Refused => "refused",
            crate::live::Failure::NoVideo => "no_video",
            crate::live::Failure::Codec(_) => "codec",
            crate::live::Failure::Unreachable(_) => "unreachable",
        };
        if let crate::live::Failure::Unreachable(detail) = &f {
            tracing::info!("live view of device {id}: {detail}");
        }
        ApiError::new(StatusCode::BAD_GATEWAY, text).with_detail("code", code)
    })
}

fn no_store(kind: &'static str, body: impl IntoResponse) -> Response {
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-store")], body).into_response()
}

/// `/live/{token}/{file}`: `index.m3u8`, `init.mp4` or `{n}.m4s`.
pub async fn file(State(state): State<AppState>, Path((token, file)): Path<(String, String)>) -> Response {
    if let Some(relayed) = state.live.relayed(&token, &file).await {
        return match relayed {
            Ok((kind, body)) => no_store(kind, body),
            Err(e) => {
                tracing::debug!("live view relayed: {e}");
                StatusCode::BAD_GATEWAY.into_response()
            }
        };
    }
    let found = match file.as_str() {
        "index.m3u8" => state.live.playlist(&token).map(|p| no_store("application/vnd.apple.mpegurl", p)),
        "init.mp4" => state.live.init(&token).map(|b| no_store("video/mp4", b)),
        f => f.strip_suffix(".m4s").and_then(|n| n.parse().ok()).and_then(|n| state.live.segment(&token, n)).map(|b| no_store("video/iso.segment", b)),
    };
    found.unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}
