use super::{Entropy, File, Metadata, Path, exclusive, sync_parent};
use crate::{open_existing, validate_vapid};
use skrynia_grant_replication::store::{self, Role};
use std::io::Write;

/// The new root is a change like any other: only a leader makes it, in a term
/// of its own, and not before it has asked the hosts it knows.
fn begin(db: &Path) -> skrynia_grant_replication::Result<()> {
    let mut conn = store::open(db)?;
    if store::host(&conn)?.role == Role::Replica || !store::known(&conn)?.is_empty() {
        return Err(
            "this host is replicated; see Replacing the root in replication/README.md".into(),
        );
    }
    store::lead(&mut conn, Role::Leader).map(drop)
}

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
    begin(db).map_err(|e| e.to_string())?;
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
