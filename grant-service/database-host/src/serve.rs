use skrynia_grant_database::Metadata;
use skrynia_publish_provider::{State, roots};
use skrynia_sqlite_provider::{Database, remote};
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::Arc,
};

fn path(name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    Ok(PathBuf::from(
        std::env::var_os(name).ok_or_else(|| format!("{name} is required"))?,
    ))
}

pub fn open_existing(path: &Path) -> Result<Database, Box<dyn std::error::Error>> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() || meta.permissions().mode() & 0o077 != 0 {
        return Err("database must be an existing private regular file (mode 0600)".into());
    }
    Database::initialize(path).map_err(|_| "open SQLite".into())
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = path("SKRYNIA_GRANT_DATABASE")?;
    let public = path("PATH_TO_NGINX_SKRYNIA_ROOT")?;
    let stage = path("PATH_TO_PUBLICATION_STAGE")?;
    let ram = path("SKRYNIA_RAM_DIR")?;
    let user = path("SKRYNIA_USER_DIR")?;
    let operator = path("SKRYNIA_OPERATOR_DIR")?;
    let versions = user.join("grant-service/versions");
    let exposed = std::fs::canonicalize(&public)?;
    for p in [&ram, &user, &operator, &stage] {
        let private = std::fs::canonicalize(p)?;
        if private.starts_with(&exposed) || exposed.starts_with(&private) {
            return Err("public root overlaps private storage".into());
        }
    }
    let db = std::fs::canonicalize(&db_path)?;
    for p in [&public, &stage, &ram, &versions] {
        if db.starts_with(std::fs::canonicalize(p)?) {
            return Err("database must be outside all publication roots".into());
        }
    }
    let _exclusive = std::fs::File::open(&db_path)?;
    _exclusive.try_lock()?;
    let database = open_existing(&db_path)?;
    let metadata = Metadata::new(database.clone());
    metadata
        .staging_budget()
        .map_err(|_| "invalid staging budget")?;
    // A deliberately revoked root is valid. Serving public reads must not
    // recreate it or require an operator to issue new credentials.
    metadata.local_root().map_err(|_| "invalid grant schema")?;
    if !metadata
        .local_vapid()
        .map_err(|_| "invalid VAPID")?
        .validate()
    {
        return Err("invalid VAPID key pair".into());
    }
    let state = Arc::new(State {
        roots: roots::open_publication(&versions, &public, &stage)?,
        lock: Default::default(),
    });
    let app = remote::router(ram, database.clone(), state);
    let bind = std::env::var("SKRYNIA_FFI_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let bind: std::net::SocketAddr = bind.parse()?;
    tokio::runtime::Runtime::new()?.block_on(async {
        let listener = tokio::net::TcpListener::bind(bind).await?;
        super::workers::start(database, versions)?;
        axum::serve(listener, app).await?;
        Ok::<(), Box<dyn std::error::Error>>(())
    })?;
    Ok(())
}
