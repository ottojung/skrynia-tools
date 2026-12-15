//! Loopback-only HTTP surface for target typed publication syscalls.

use super::abi;
use super::config::Config;
use super::fs;
use super::roots::Roots;
use axum::body::Bytes;
use axum::extract::State as AxumState;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json};
use axum::{Router, routing::get, routing::post};
use std::sync::Arc;
mod state;
use state::HttpState;
pub async fn run(config: Config) -> Result<(), String> {
    let state = Arc::new(HttpState::new(config.roots));
    let app = Router::new()
        .route("/syscalls_list", get(syscalls_list))
        .route("/publish", post(publish))
        .route("/unpublish", post(unpublish))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .map_err(|e| format!("cannot bind {}: {e}", config.bind))?;
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("provider serve failed: {e}"))
}

/// Kernel discovery advertises the exact ordered integer signatures.
async fn syscalls_list() -> Json<serde_json::Value> {
    Json(abi::syscalls_list())
}

async fn publish(AxumState(state): AxumState<Arc<HttpState>>, body: Bytes) -> impl IntoResponse {
    respond(&state, &body, true)
}

async fn unpublish(AxumState(state): AxumState<Arc<HttpState>>, body: Bytes) -> impl IntoResponse {
    respond(&state, &body, false)
}

fn respond(state: &Arc<HttpState>, body: &[u8], publish: bool) -> (StatusCode, Vec<u8>) {
    let code = match abi::decode(body) {
        Ok(ticket) => match fs::call(&state.publication, &state.requests, ticket, publish) {
            Ok(code) => code,
            Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, Vec::new()),
        },
        Err(_) => return (StatusCode::BAD_REQUEST, Vec::new()),
    };
    (StatusCode::OK, abi::encode(code))
}
