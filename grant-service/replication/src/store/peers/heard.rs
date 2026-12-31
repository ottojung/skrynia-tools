use super::*;

/// Repeated identical reports are written only every 15 seconds.
pub fn saw(conn: &Connection, name: &str, role: Role, term: i64, sequence: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO replication_peers VALUES(?1,?2,?3,?4,?5,NULL,NULL)
        ON CONFLICT(name) DO UPDATE SET role=?2,term=?3,sequence=?4,seen_at=?5
        WHERE (role,term,sequence) IS NOT (?2,?3,?4) OR seen_at NOT BETWEEN ?5-15000 AND ?5",
        params![name, role.text(), term, sequence, now()],
    )?;
    Ok(())
}

/// The named host has reached this one.
pub fn asked(conn: &Connection, name: &str) -> Result<()> {
    conn.execute(
        "UPDATE replication_peers SET asked_at=?2 WHERE name=?1
        AND (asked_at IS NULL OR asked_at NOT BETWEEN ?2-15000 AND ?2)",
        params![name, now()],
    )?;
    Ok(())
}

/// Keep the change log from this position for the named host.
pub fn retain(conn: &Connection, name: &str, position: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO replication_peers(name,retained) VALUES(?1,?2)
        ON CONFLICT(name) DO UPDATE SET retained=?2 WHERE retained IS NOT ?2",
        params![name, position],
    )?;
    Ok(())
}

/// The operator let this host serve without the hosts that it knows but that
/// are not configured any more.
pub fn forget_peers(conn: &Connection, keep: &[String]) -> Result<()> {
    for k in known(conn)?.iter().filter(|k| !keep.contains(&k.name)) {
        conn.execute("DELETE FROM replication_peers WHERE name=?1", [&k.name])?;
    }
    Ok(())
}
