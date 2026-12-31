use super::*;

/// Begin a new term on this host. The caller has established that no other
/// host leads. The log is kept for every known host, so that each can follow
/// from its own position.
pub fn lead(conn: &mut Connection, from: Role) -> Result<i64> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let h = host(&tx)?;
    if h.role != from {
        return Err(format!("this host is already a {}", h.role.text()).into());
    }
    if h.term == 0 {
        return Err("this replica has never completed a copy".into());
    }
    let highest: i64 = tx.query_row(
        "SELECT max(coalesce(max(term),0),?1) FROM replication_peers",
        [h.term],
        |r| r.get(0),
    )?;
    let low: i64 = tx.query_row("SELECT random()&1048575", [], |r| r.get(0))?;
    let term = ((round(highest) + 1) << 20) | low;
    tx.execute(
        "INSERT INTO replication_terms VALUES(?1,?2)",
        params![term, h.sequence],
    )?;
    tx.execute(
        "UPDATE replication_host SET role='leader',term=?1,cleared=1,handover=NULL",
        [term],
    )?;
    tx.execute("UPDATE replication_peers SET retained=?1", [h.pruned])?;
    tx.commit()?;
    Ok(term)
}

/// Another host leads a newer term. The position is kept in the old term.
pub fn follow(conn: &Connection) -> Result<()> {
    conn.execute(
        "UPDATE replication_host SET role='replica',cleared=0,handover=NULL",
        [],
    )?;
    Ok(())
}
