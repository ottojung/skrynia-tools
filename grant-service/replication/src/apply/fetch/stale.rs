use super::*;
use std::collections::HashSet;

/// Delete what earlier attempts fetched and this batch no longer names.
/// Otherwise a copy that keeps failing would collect every version of an
/// object that changes often.
pub(super) fn discard_stale(conn: &Connection, file: &mut File) -> Result<()> {
    let mut all = conn.prepare("SELECT version FROM replication_files")?;
    let mut stale = all
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<HashSet<String>, _>>()?;
    if stale.is_empty() {
        return Ok(());
    }
    file.seek(SeekFrom::Start(0))?;
    batch::scan(&*file, |t, _, _, row| {
        if let Some(w) = row.map(|r| wanted(t, r)).transpose()?.flatten() {
            stale.remove(&w.version);
        }
        Ok(())
    })?;
    store::discard(conn, &stale.into_iter().collect::<Vec<_>>())
}
