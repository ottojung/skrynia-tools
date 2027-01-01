use super::{Database, Error, Local, replicate};
use skrynia_grant_replication::server::Shared;
use std::{net::SocketAddr, sync::Arc};

/// Serve provider calls until a planned switch asks to stop.
pub(super) async fn listen(
    app: axum::Router,
    database: Database,
    local: Local,
    shared: Option<Arc<Shared>>,
    push: crate::Push,
) -> Result<(), Error> {
    let bind = std::env::var("SKRYNIA_FFI_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let listener = tokio::net::TcpListener::bind(bind.parse::<SocketAddr>()?).await?;
    let peers = shared.as_ref().map_or(vec![], |s| s.config.names());
    replicate::begin(&local, &database, &peers).map_err(|e| e.to_string())?;
    crate::start_workers(database, local, shared.clone(), push)?;
    let stop = Arc::new(tokio::sync::Notify::new());
    if let Some(shared) = shared {
        replicate::watch(shared, stop.clone());
    }
    axum::serve(listener, app)
        .with_graceful_shutdown(async move { stop.notified().await })
        .await?;
    Ok(())
}
