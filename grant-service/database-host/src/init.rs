//! Offline fresh bootstrap; deliberately no old-format reader or migration.
use skrynia_grant_database::{DEFAULT_STAGE_BYTES, DEFAULT_STAGE_UPLOADS, Metadata};
use skrynia_grant_model::{Error, Random};
use skrynia_grant_push::PushConfig;
use skrynia_sqlite_provider::Database;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

struct Entropy;
impl Random for Entropy {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), Error> {
        File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(bytes))
            .map_err(|_| Error::RandomFailed)
    }
}

fn exclusive(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

fn sync_parent(path: &Path) -> std::io::Result<()> {
    File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?
    .sync_all()
}

pub fn initialize(db: &Path, credentials: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if credentials.exists() {
        return Err("credential output already exists".into());
    }
    let limit = |name: &str, default: u64| -> Result<u64, Box<dyn std::error::Error>> {
        match std::env::var_os(name) {
            None => Ok(default),
            Some(v) => Ok(v.to_str().ok_or("non-UTF8 staging limit")?.parse()?),
        }
    };
    let bytes = limit("SKRYNIA_MAX_STAGING_BYTES", DEFAULT_STAGE_BYTES)?;
    let uploads = limit("SKRYNIA_MAX_STAGING_UPLOADS", DEFAULT_STAGE_UPLOADS)?;
    if !(1..=9_007_199_254_740_991).contains(&bytes) || !(1..=1_000_000).contains(&uploads) {
        return Err("invalid staging limits".into());
    }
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

/// Recreate a revoked root only on an explicit, offline operator request.
/// Never reset the existing objects, VAPID identity, or quota settings.
pub fn bootstrap(db: &Path, credentials: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if credentials.exists() {
        return Err("credential output already exists".into());
    }
    let _exclusive = File::open(db)?;
    _exclusive.try_lock()?;
    let metadata = Metadata::new(super::serve::open_existing(db)?);
    metadata
        .staging_budget()
        .map_err(|_| "invalid staging budget")?;
    if !metadata
        .local_vapid()
        .map_err(|_| "invalid VAPID")?
        .validate()
    {
        return Err("invalid VAPID key pair".into());
    }
    metadata
        .startup(&mut Entropy)
        .map_err(|_| "bootstrap grant root")?;
    export_root(db, credentials)
}

pub fn export_root(db: &Path, credentials: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let metadata = Metadata::new(super::serve::open_existing(db)?);
    let (id, token) = metadata
        .local_root()
        .map_err(|_| "read root")?
        .ok_or("root not initialized")?;
    let mut out = exclusive(credentials)?;
    writeln!(out, "{id}\n{token}")?;
    out.sync_all()?;
    sync_parent(credentials)?;
    Ok(())
}
