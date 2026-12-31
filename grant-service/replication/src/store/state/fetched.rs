use super::*;

/// A copy that was cut short by a change of leader left files that no row
/// names. Only a replica may still need them.
pub fn discard_fetched(conn: &Connection) -> Result<()> {
    let mut all = conn.prepare("SELECT version FROM replication_files")?;
    let all = all.query_map([], |r| r.get(0))?;
    discard(conn, &all.collect::<std::result::Result<Vec<_>, _>>()?)
}

/// Delete these fetched files, unless a row names them or a
/// refused publish may return to them.
pub fn discard(conn: &Connection, versions: &[String]) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    for v in versions {
        tx.execute(
            "INSERT INTO retired_versions(version) SELECT ?1
        WHERE NOT EXISTS(SELECT 1 FROM objects WHERE version=?1)
        AND NOT EXISTS(SELECT 1 FROM publications WHERE version=?1)
        AND NOT EXISTS(SELECT 1 FROM publication_pending WHERE prior_version=?1)
        ON CONFLICT(version) DO NOTHING",
            [v],
        )?;
        tx.execute("DELETE FROM replication_files WHERE version=?1", [v])?;
    }
    Ok(tx.commit()?)
}
