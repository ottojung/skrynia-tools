use super::{Database, Error, Metadata, Path};
use std::os::unix::fs::PermissionsExt;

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
