use super::{present::present, *};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};

/// Fetch the files the batch names and this host lacks. A file gets its final
/// name only when it is complete, verified and synced.
pub fn fetch(
    conn: &Connection,
    file: &mut File,
    versions: &Path,
    stage: &Path,
    mut get: impl FnMut(&Wanted, &mut File) -> Result<()>,
) -> Result<usize> {
    file.seek(SeekFrom::Start(0))?;
    let mut fetched = 0;
    let named = "SELECT 1 FROM objects WHERE version=?1 UNION ALL SELECT 1 FROM publications WHERE version=?1";
    let mut named = conn.prepare(named)?;
    batch::scan(&*file, |t, _, _, row| {
        let Some(w) = row.map(|r| wanted(t, r)).transpose()?.flatten() else {
            return Ok(());
        };
        let path = versions.join(&w.version);
        if present(&path, &w, named.exists([&w.version])?)? {
            return Ok(());
        }
        conn.execute(
            "INSERT INTO replication_files VALUES(?1) ON CONFLICT DO NOTHING",
            [&w.version],
        )?;
        let mut part = tempfile::Builder::new()
            .prefix(".incoming-")
            // The web server reads public files through this inode.
            .permissions(Permissions::from_mode(0o666))
            .tempfile_in(stage)?;
        get(&w, part.as_file_mut())?;
        part.as_file().sync_all()?;
        part.persist(&path)?;
        fetched += 1;
        Ok(())
    })?;
    // An earlier attempt may have stopped before this.
    if conn
        .prepare("SELECT 1 FROM replication_files")?
        .exists([])?
    {
        File::open(versions)?.sync_all()?;
    }
    Ok(fetched)
}
