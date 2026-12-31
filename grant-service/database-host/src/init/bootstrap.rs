use super::{Entropy, File, Metadata, Path, exclusive, sync_parent};
use crate::{open_existing, validate_vapid};
use std::io::Write;

/// Recreate a revoked root only on an explicit, offline operator request.
/// Never reset the existing objects, VAPID identity, or quota settings.
pub fn bootstrap(db: &Path, credentials: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if credentials.exists() {
        return Err("credential output already exists".into());
    }
    let _exclusive = File::open(db)?;
    _exclusive.try_lock()?;
    let metadata = Metadata::new(open_existing(db)?);
    metadata
        .staging_budget()
        .map_err(|_| "invalid staging budget")?;
    validate_vapid(&metadata)?;
    metadata
        .startup(&mut Entropy)
        .map_err(|_| "bootstrap grant root")?;
    export_root(db, credentials)
}

pub fn export_root(db: &Path, credentials: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let metadata = Metadata::new(open_existing(db)?);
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
