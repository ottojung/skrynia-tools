use super::*;

mod download;
mod present;
mod stale;
mod verified;
use download::download;
use present::Present;
use stale::discard_stale;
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
    discard_stale(conn, file)?;
    file.seek(SeekFrom::Start(0))?;
    let mut fetched = 0;
    let mut present = Present::new(conn)?;
    let mut done = Verified::new(conn, versions);
    let all = batch::scan(&*file, |t, k, _, row| {
        let Some(w) = row.map(|r| wanted(t, r)).transpose()?.flatten() else {
            return Ok(());
        };
        let path = versions.join(&w.version);
        let named = |e| format!("{t} {k}, file {}: {e}", w.version);
        if present.recorded(&path, &w).map_err(named)? {
            return Ok(());
        }
        if !present::matches(&path, &w).map_err(named)? {
            conn.execute(
                "INSERT INTO replication_files(version) VALUES(?1) ON CONFLICT DO NOTHING",
                [&w.version],
            )?;
            download(stage, &path, |to| get(&w, to)).map_err(named)?;
            fetched += 1;
        }
        done.add(w)
    });
    // Also after a failure: the next attempt then need not read them again.
    done.record()?;
    all?;
    Ok(fetched)
}
