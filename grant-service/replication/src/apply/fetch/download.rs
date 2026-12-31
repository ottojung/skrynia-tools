use super::*;
use std::{fs::Permissions, os::unix::fs::PermissionsExt};

pub(super) fn download(
    stage: &Path,
    path: &Path,
    get: impl FnOnce(&mut File) -> Result<()>,
) -> Result<()> {
    let mut part = tempfile::Builder::new()
        .prefix(".incoming-")
        // The web server reads public files through this inode.
        .permissions(Permissions::from_mode(0o666))
        .tempfile_in(stage)?;
    get(part.as_file_mut())?;
    part.as_file().sync_all()?;
    part.persist(path)?;
    Ok(())
}
