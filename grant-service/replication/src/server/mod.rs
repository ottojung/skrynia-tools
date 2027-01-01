//! Private endpoint for the other hosts. It must be reachable only through
//! an encrypted private network; every request carries the shared secret.
use crate::{Result, batch, config::Config, identifier, store};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path as Param, Query, Request, State},
    http::{
        HeaderMap, StatusCode,
        header::{AUTHORIZATION, CONNECTION},
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use std::sync::Arc;

mod batches;
mod claim;
mod files;
mod holds;
mod news;
mod report;
mod secret;
mod shared;
mod status;
mod waiting;

use holds::Holds;
use news::until_news;
pub use report::{Claim, Seen, Status};
pub use shared::Shared;

pub const NAME: &str = "x-skrynia-host";
type Failure = (StatusCode, String);
fn failed(e: impl std::fmt::Display) -> Failure {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

/// Answer with the result of blocking work.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> std::result::Result<T, Failure> {
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(failed)?.map_err(failed)
}

pub fn router(shared: Arc<Shared>) -> Router {
    Router::new()
        .route("/status", get(status::status))
        .route("/claim", post(claim::claim))
        .route("/batch", post(batches::batches))
        .route("/files/{version}", get(files::file))
        .layer(DefaultBodyLimit::disable())
        .layer(middleware::from_fn_with_state(
            shared.clone(),
            secret::authorize,
        ))
        .with_state(shared)
}
