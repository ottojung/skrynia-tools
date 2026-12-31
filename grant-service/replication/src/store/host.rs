use super::*;

#[derive(Clone, Debug)]
pub struct Host {
    pub role: Role,
    pub term: i64,
    pub cleared: bool,
    pub handover: Option<String>,
    pub sequence: i64,
    pub pruned: i64,
    pub changed: i64,
    pub rows: i64,
}

pub fn host(conn: &Connection) -> Result<Host> {
    Ok(conn.query_row(
        "SELECT h.role,h.term,h.cleared,h.handover,s.sequence,s.pruned,s.changed,s.rows
        FROM replication_host h JOIN replication_state s ON s.singleton=h.singleton",
        [],
        |r| {
            Ok(Host {
                role: if r.get::<_, String>(0)? == "leader" {
                    Role::Leader
                } else {
                    Role::Replica
                },
                term: r.get(1)?,
                cleared: r.get(2)?,
                handover: r.get(3)?,
                sequence: r.get(4)?,
                pruned: r.get(5)?,
                changed: r.get(6)?,
                rows: r.get(7)?,
            })
        },
    )?)
}
