//! Private HTTP scalar FFI. Payloads are in the pinned shared RAM instance.
use super::{abi, config::Config, fs, roots::PublicationRoots};
use axum::{
    Router,
    routing::{get, post},
};
use libskrynia::ram::Ram;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
mod routes;
mod state;
use state::HttpState;

pub async fn run(config: Config) -> Result<(), String> {
    let state = Arc::new(HttpState::new(config.roots, config.ram));
    let app = Router::new()
        .route("/syscalls_list", get(routes::discover))
        .route("/publish", post(routes::publish))
        .route("/unpublish", post(routes::unpublish))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .map_err(|e| e.to_string())?;
    axum::serve(listener, app).await.map_err(|e| e.to_string())
}
