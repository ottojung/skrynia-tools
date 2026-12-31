use super::*;
use std::{fs::Permissions, os::unix::fs::PermissionsExt};

mod present;
mod verified;
use present::Present;
use verified::Verified;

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
    let mut present = Present::new(conn)?;
    let mut done = Verified::new(conn, versions);
    let all = batch::scan(&*file, |t, _, _, row| {
        let Some(w) = row.map(|r| wanted(t, r)).transpose()?.flatten() else {
            return Ok(());
        };
        let path = versions.join(&w.version);
        if present.recorded(&path, &w)? {
            return Ok(());
        }
        if !present::matches(&path, &w)? {
            conn.execute(
                "INSERT INTO replication_files(version) VALUES(?1) ON CONFLICT DO NOTHING",
                [&w.version],
            )?;
            download(stage, &path, |to| get(&w, to))?;
            fetched += 1;
        }
        done.add(w)
    });
    // Also after a failure: the next attempt then need not read them again.
    done.record()?;
    all?;
    Ok(fetched)
}

fn download(stage: &Path, path: &Path, get: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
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
