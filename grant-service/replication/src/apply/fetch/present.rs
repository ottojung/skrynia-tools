use super::*;
use rusqlite::Statement;
use std::io::ErrorKind;

/// Files known to be complete: those that a row names, and those that an
/// earlier attempt recorded.
pub(super) struct Present<'a>(Statement<'a>);

impl<'a> Present<'a> {
    pub(super) fn new(conn: &'a Connection) -> Result<Self> {
        Ok(Self(conn.prepare(
            "SELECT 1 FROM objects WHERE version=?1 UNION ALL SELECT 1 FROM publications WHERE version=?1
            UNION ALL SELECT 1 FROM replication_files WHERE version=?1 AND sha256=?2",
        )?))
    }

    pub(super) fn recorded(&mut self, path: &Path, w: &Wanted) -> Result<bool> {
        if !self.0.exists([&w.version, &w.sha256])? {
            return Ok(false);
        }
        match length(path)? {
            Some(n) if n != w.bytes => Err("the file on this host is damaged".into()),
            found => Ok(found.is_some()),
        }
    }
}

/// A file that nothing vouches for may be left from a copy that was
/// abandoned, so its content is checked.
pub(super) fn matches(path: &Path, w: &Wanted) -> Result<bool> {
    Ok(length(path)?.is_some_and(|n| n == w.bytes)
        && partial::verified(File::open(path)?, w, &mut std::io::sink()).is_ok()
        && File::open(path)?.sync_all().is_ok())
}

fn length(path: &Path) -> Result<Option<u64>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(Some(m.len())),
        Ok(_) => Err("not a file on this host".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
