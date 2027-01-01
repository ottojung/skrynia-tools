use super::*;

/// A host that missed more periods of leadership must be created again.
const TERMS_KEPT: i64 = 256;

/// Begin a new term on this host. The caller has established that no other
/// host leads. The term starts from the time, so that it is newer than terms
/// this host never heard of, and object files get names no host has
/// used. The log is kept for every known host, so that each can follow from
/// its own position.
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
    let term = ((highest >> 20) + 1).max(now() / 1000) << 20 | low;
    tx.execute(
        "INSERT INTO replication_terms VALUES(?1,?2)",
        params![term, h.sequence],
    )?;
    tx.execute(
        "DELETE FROM replication_terms WHERE term NOT IN
        (SELECT term FROM replication_terms ORDER BY term DESC LIMIT ?1)",
        [TERMS_KEPT],
    )?;
    tx.execute(
        "UPDATE replication_host SET role='leader',term=?1,cleared=1,serving=0,handover=NULL",
        [term],
    )?;
    // Without any name allocated, there is nothing to remember.
    tx.execute(
        "INSERT INTO earlier_namespaces SELECT namespace FROM version_sequence WHERE counter>0",
        [],
    )?;
    tx.execute(
        "UPDATE version_sequence SET namespace=lower(hex(randomblob(8))),counter=0",
        [],
    )?;
    tx.execute(
        "UPDATE replication_peers SET retained=?1 WHERE term IS NOT NULL",
        [h.pruned],
    )?;
    tx.commit()?;
    Ok(term)
}

/// Begin a new term on a leader that serves, so that a host waiting with a
/// newer term, but without the right to serve, follows this one.
pub fn outrank(conn: &mut Connection) -> Result<i64> {
    let term = lead(conn, Role::Leader)?;
    start_serving(conn)?;
    Ok(term)
}
