use super::*;

mod expected;
mod heard;
pub use expected::{expect, met};
pub use heard::{asked, forget_peers, retain, saw};

#[derive(Clone, Debug)]
pub struct Known {
    pub name: String,
    pub role: Option<String>,
    pub term: Option<i64>,
    pub sequence: Option<i64>,
    pub seen_at: Option<i64>,
    pub asked_at: Option<i64>,
    pub retained: Option<i64>,
}

pub fn known(conn: &Connection) -> Result<Vec<Known>> {
    let mut s = conn.prepare_cached(
        "SELECT name,role,term,sequence,seen_at,asked_at,retained FROM replication_peers ORDER BY name",
    )?;
    Ok(s.query_map([], |r| {
        Ok(Known {
            name: r.get(0)?,
            role: r.get(1)?,
            term: r.get(2)?,
            sequence: r.get(3)?,
            seen_at: r.get(4)?,
            asked_at: r.get(5)?,
            retained: r.get(6)?,
        })
    })?
    .collect::<std::result::Result<_, _>>()?)
}
