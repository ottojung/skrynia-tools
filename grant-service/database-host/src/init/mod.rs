//! Offline fresh bootstrap; deliberately no old-format reader or migration.
use skrynia_grant_database::{DEFAULT_STAGE_BYTES, DEFAULT_STAGE_UPLOADS, Metadata};
use skrynia_grant_push::PushConfig;
use skrynia_sqlite_provider::Database;
use std::{fs::File, path::Path};

mod bootstrap;
mod files;
mod limits;

pub use bootstrap::{bootstrap, export_root};
use files::{Entropy, exclusive, sync_parent};

pub fn initialize(db: &Path, credentials: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if credentials.exists() {
        return Err("credential output already exists".into());
    }
    let (bytes, uploads) = limits::staging()?;
    let exclusive = exclusive(db)?;
    exclusive.try_lock()?;
    exclusive.sync_all()?;
    sync_parent(db)?;
    let metadata = Metadata::new(Database::initialize(db).map_err(|_| "initialize SQLite")?);
    metadata
        .initialize()
        .map_err(|_| "initialize grant schema")?;
    metadata
        .configure_staging(bytes, uploads)
        .map_err(|_| "configure staging budget")?;
    metadata
        .startup(&mut Entropy)
        .map_err(|_| "initialize grant root")?
        .ok_or("root already exists")?;
    metadata
        .startup_push(PushConfig::default(), &mut Entropy)
        .map_err(|_| "initialize VAPID")?;
    export_root(db, credentials)
}
