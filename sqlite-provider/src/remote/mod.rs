//! A separate HTTP provider using the kernel's existing named FFI protocol.
use crate::{Database, publication, shared};
use axum::{
    Router,
    routing::{get, post},
};
use libskrynia::ram::Ram;
use skrynia_publish_provider::State;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
mod attachment;
mod routes;
mod wire;

struct Provider {
    dir: PathBuf,
    ram: Mutex<Option<Arc<Ram>>>,
    database: Database,
    publication: Arc<State>,
}

/// The caller binds this router only on the trusted provider network.
/// Discovery pins a live RAM instance; calls never reopen a RAM pathname.
pub fn router(dir: PathBuf, database: Database, publication: Arc<State>) -> Router {
    let state = Arc::new(Provider {
        dir,
        ram: Mutex::new(None),
        database,
        publication,
    });
    Router::new()
        .route("/syscalls_list", get(routes::discover))
        .route("/sql_batch", post(routes::batch))
        .route("/sql_publication", post(routes::publish))
        .with_state(state)
}
