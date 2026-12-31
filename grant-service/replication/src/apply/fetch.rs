use super::*;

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
    batch::scan(&*file, |t, _, _, row| {
        let Some(w) = row.map(|r| wanted(t, r)).transpose()?.flatten() else {
            return Ok(());
        };
        let path = versions.join(&w.version);
        if present(&path, &w)? {
            return Ok(());
        }
        conn.execute(
            "INSERT INTO replication_files VALUES(?1) ON CONFLICT DO NOTHING",
            [&w.version],
        )?;
        let mut part = tempfile::Builder::new()
            .prefix(".incoming-")
            .tempfile_in(stage)?;
        get(&w, part.as_file_mut())?;
        part.as_file().sync_all()?;
        part.persist(&path)?;
        fetched += 1;
        Ok(())
    })?;
    if fetched > 0 {
        File::open(versions)?.sync_all()?;
    }
    Ok(fetched)
}

fn present(path: &Path, w: &Wanted) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && m.len() == w.bytes => Ok(true),
        Ok(_) => Err("unexpected object file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
