use super::*;

#[derive(Clone, Debug)]
pub struct Host {
    pub role: Role,
    pub term: i64,
    pub cleared: bool,
    pub serving: bool,
    pub handover: Option<String>,
    pub sequence: i64,
    pub pruned: i64,
    pub changed: i64,
    pub rows: i64,
    pub complete_at: Option<i64>,
}

impl Host {
    /// Serves, or has the operator's permission and is about to.
    pub fn serves(&self) -> bool {
        self.role == Role::Leader && (self.serving || self.cleared)
    }
}

pub fn host(conn: &Connection) -> Result<Host> {
    Ok(conn.query_row(
        "SELECT h.role,h.term,h.cleared,h.serving,h.handover,s.sequence,s.pruned,s.changed,s.rows,h.complete_at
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
                serving: r.get(3)?,
                handover: r.get(4)?,
                sequence: r.get(5)?,
                pruned: r.get(6)?,
                changed: r.get(7)?,
                rows: r.get(8)?,
                complete_at: r.get(9)?,
            })
        },
    )?)
}
