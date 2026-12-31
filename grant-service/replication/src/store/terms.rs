use super::*;

/// How many times leadership has moved, for people to read.
pub fn round(term: i64) -> i64 {
    term >> 20
}

pub fn terms(conn: &Connection) -> Result<Vec<(i64, i64)>> {
    let mut s = conn.prepare_cached("SELECT term,start FROM replication_terms ORDER BY term")?;
    Ok(s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?)
}
