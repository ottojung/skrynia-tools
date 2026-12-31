use skrynia_grant_database::Metadata;
use skrynia_publish_provider::{State, roots};
use skrynia_sqlite_provider::{Database, remote};
use std::{path::Path, sync::Arc};

mod open;
mod paths;

pub use open::{open_existing, validate_vapid};
use paths::Paths;

type Error = Box<dyn std::error::Error>;

pub fn run() -> Result<(), Error> {
    let paths = Paths::from_env()?;
    paths.check_separation()?;
    let _exclusive = std::fs::File::open(&paths.database)?;
    _exclusive.try_lock()?;
    let database = open_existing(&paths.database)?;
    let metadata = Metadata::new(database.clone());
    metadata
        .staging_budget()
        .map_err(|_| "invalid staging budget")?;
    // A deliberately revoked root is valid. Serving public reads must not
    // recreate it or require an operator to issue new credentials.
    metadata.local_root().map_err(|_| "invalid grant schema")?;
    validate_vapid(&metadata)?;
    let state = Arc::new(State {
        roots: roots::open_publication(&paths.versions, &paths.public, &paths.stage)?,
        lock: Default::default(),
    });
    let app = remote::router(paths.ram, database.clone(), state);
    let bind = std::env::var("SKRYNIA_FFI_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let bind: std::net::SocketAddr = bind.parse()?;
    tokio::runtime::Runtime::new()?.block_on(async {
        let listener = tokio::net::TcpListener::bind(bind).await?;
        crate::start_workers(database, paths.versions)?;
        axum::serve(listener, app).await?;
        Ok(())
    })
}
