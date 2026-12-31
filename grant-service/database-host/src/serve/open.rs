use super::{Database, Error, Metadata, Path};
use std::os::unix::fs::PermissionsExt;

/// One provider for each database. An operator command may look at the lock
/// for a moment, so do not give up at once.
pub(super) fn lock(path: &Path) -> Result<std::fs::File, Error> {
    let file = std::fs::File::open(path)?;
    for _ in 0..40 {
        if file.try_lock().is_ok() {
            return Ok(file);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("another provider uses this database".into())
}

pub fn open_existing(path: &Path) -> Result<Database, Error> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() || meta.permissions().mode() & 0o077 != 0 {
        return Err("database must be an existing private regular file (mode 0600)".into());
    }
    Database::initialize(path).map_err(|_| "open SQLite".into())
}

pub fn validate_vapid(metadata: &Metadata<Database>) -> Result<(), Error> {
    let vapid = metadata.local_vapid().map_err(|_| "invalid VAPID")?;
    if !vapid.validate() {
        return Err("invalid VAPID key pair".into());
    }
    Ok(())
}
