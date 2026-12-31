use super::*;

#[derive(Clone, Debug)]
pub struct Known {
    pub name: String,
    pub role: Option<String>,
    pub term: Option<i64>,
    pub sequence: Option<i64>,
    pub seen_at: Option<i64>,
    pub retained: Option<i64>,
}

pub fn known(conn: &Connection) -> Result<Vec<Known>> {
    let mut s = conn.prepare_cached(
        "SELECT name,role,term,sequence,seen_at,retained FROM replication_peers ORDER BY name",
    )?;
    Ok(s.query_map([], |r| {
        Ok(Known {
            name: r.get(0)?,
            role: r.get(1)?,
            term: r.get(2)?,
            sequence: r.get(3)?,
            seen_at: r.get(4)?,
            retained: r.get(5)?,
        })
    })?
    .collect::<std::result::Result<_, _>>()?)
}

/// Repeated identical reports are written only every 15 seconds.
pub fn saw(conn: &Connection, name: &str, role: Role, term: i64, sequence: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO replication_peers VALUES(?1,?2,?3,?4,?5,NULL)
        ON CONFLICT(name) DO UPDATE SET role=?2,term=?3,sequence=?4,seen_at=?5
        WHERE (role,term,sequence) IS NOT (?2,?3,?4) OR seen_at NOT BETWEEN ?5-15000 AND ?5",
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
