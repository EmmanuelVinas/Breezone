//! The MQTT broker of Breezone, turned on or off from the settings (administrators only: the
//! answer holds its password).

use crate::auth::AdminUser;
use crate::broker::{self, Status};
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::State;
use axum::Json;
use serde::Deserialize;

pub async fn get(_admin: AdminUser, State(state): State<AppState>) -> ApiResult<Json<Status>> {
    broker::status(&state).await.map(Json).map_err(|e| ApiError::internal(e.to_string()))
}

#[derive(Deserialize)]
pub struct Choice {
    on: bool,
}

pub async fn put(_admin: AdminUser, State(state): State<AppState>, Json(choice): Json<Choice>) -> ApiResult<Json<Status>> {
    broker::set(&state, choice.on).await.map(Json).map_err(|e| ApiError::conflict(e.to_string()))
}
