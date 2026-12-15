use super::{Arc, Provider, publication, shared, wire};
use axum::{body::Bytes, extract::State, http::StatusCode, response::Json};
mod execute;

pub(super) async fn discover(
    State(state): State<Arc<Provider>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    state
        .discover()
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(wire::discover()))
}
pub(super) async fn batch(
    State(state): State<Arc<Provider>>,
    body: Bytes,
) -> Result<Vec<u8>, StatusCode> {
    execute::run(state, body, execute::Operation::Batch).await
}
pub(super) async fn publish(
    State(state): State<Arc<Provider>>,
    body: Bytes,
) -> Result<Vec<u8>, StatusCode> {
    execute::run(state, body, execute::Operation::Publish).await
}
