use super::*;

mod download;
mod group;
mod missing;
mod present;
mod stale;
mod verified;
use download::download;
use group::each;
use missing::{Missing, Named};
use present::Present;
use stale::discard_stale;
use verified::{Verified, full};

/// Fetch the files the batch names and this host lacks, several at once. A
/// file gets its final name only when it is complete, verified and synced.
pub fn fetch(
    conn: &Connection,
    file: &mut File,
    [versions, stage]: [&Path; 2],
    at_once: usize,
    get: impl Fn(&Wanted, &mut File) -> Result<()> + Sync,
) -> Result<usize> {
    discard_stale(conn, file)?;
    file.seek(SeekFrom::Start(0))?;
    let mut missing = Missing {
        conn,
        versions,
        stage,
        at_once,
        get,
        next: vec![],
        fetched: 0,
    };
    let mut present = Present::new(conn)?;
    let mut done = Verified::new(conn, versions);
    let all = batch::scan(&*file, |t, k, _, row| {
        let Some(file) = row.map(|r| wanted(t, r)).transpose()?.flatten() else {
            return Ok(());
        };
        // An object and its publication often name the same file.
        if missing.full() || missing.names(&file.version) {
            missing.fetch(&mut done)?;
        }
        let (path, row) = (versions.join(&file.version), format!("{t} {k}"));
        let n = Named { row, file };
        if present.recorded(&path, &n.file).map_err(|e| n.error(e))? {
            return Ok(());
        }
        if present::matches(&path, &n.file).map_err(|e| n.error(e))? {
            return done.add(n.file);
        }
        missing.next.push(n);
        Ok(())
    })
    .and_then(|_| missing.fetch(&mut done));
    // Also after a failure: the next attempt then need not read them again.
    done.record()?;
    all?;
    Ok(missing.fetched)
}
