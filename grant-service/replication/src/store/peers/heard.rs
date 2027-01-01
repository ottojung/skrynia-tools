use super::*;

/// The named host answered. Repeated identical reports are written only every
/// 15 seconds.
pub fn saw(conn: &Connection, name: &str, role: Role, term: i64, sequence: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO replication_peers VALUES(?1,?2,?3,?4,?5,NULL,NULL)
        ON CONFLICT(name) DO UPDATE SET role=?2,term=?3,sequence=?4,seen_at=?5
        WHERE (role,term,sequence) IS NOT (?2,?3,?4) OR seen_at IS NULL
        OR seen_at NOT BETWEEN ?5-15000 AND ?5",
        params![name, role.text(), term, sequence, now()],
    )?;
    Ok(())
}

/// The named host has reached this one. This is kept apart, because a link
/// can fail in one direction only.
pub fn asked(conn: &Connection, name: &str, role: Role, term: i64, sequence: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO replication_peers VALUES(?1,?2,?3,?4,NULL,?5,NULL)
        ON CONFLICT(name) DO UPDATE SET role=?2,term=?3,sequence=?4,asked_at=?5
        WHERE (role,term,sequence) IS NOT (?2,?3,?4) OR asked_at IS NULL
        OR asked_at NOT BETWEEN ?5-15000 AND ?5",
        params![name, role.text(), term, sequence, now()],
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
