use super::{Database, Error, Local, Stop, replicate};
use skrynia_grant_replication::server::Shared;
use std::{net::SocketAddr, sync::Arc};

/// Serve provider calls until a planned switch or a signal ends it.
pub(super) async fn listen(
    app: axum::Router,
    database: Database,
    local: Local,
    shared: Option<Arc<Shared>>,
    push: crate::Push,
    stop: &Stop,
) -> Result<(), Error> {
    let bind = std::env::var("SKRYNIA_FFI_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let listener = tokio::net::TcpListener::bind(bind.parse::<SocketAddr>()?).await?;
    let peers = shared.as_ref().map_or(vec![], |s| s.config.names());
    replicate::begin(&local, &database, &peers).map_err(|e| e.to_string())?;
    crate::start_workers(database, local, shared.clone(), push)?;
    stop.serving();
    let calls = stop.calls.clone();
    if let Some(shared) = shared {
        replicate::watch(shared, calls.clone());
    }
    axum::serve(listener, app)
        .with_graceful_shutdown(async move { calls.notified().await })
        .await?;
    Ok(())
}
