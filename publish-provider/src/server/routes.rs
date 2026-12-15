use super::{Arc, HttpState, abi};
use axum::{body::Bytes, extract::State, http::StatusCode, response::Json};
mod execute;

pub(super) async fn discover(
    State(state): State<Arc<HttpState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    state
        .discover()
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(abi::syscalls_list()))
}
pub(super) async fn publish(
    State(state): State<Arc<HttpState>>,
    body: Bytes,
) -> Result<Vec<u8>, StatusCode> {
    execute::run(state, body, true).await
}
pub(super) async fn unpublish(
    State(state): State<Arc<HttpState>>,
    body: Bytes,
) -> Result<Vec<u8>, StatusCode> {
    execute::run(state, body, false).await
}
