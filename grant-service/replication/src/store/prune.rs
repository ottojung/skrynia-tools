use super::*;

/// Drop log records every host has. Past the limit, stop keeping them for
/// the host furthest behind; it is brought back by a full pass. Returns the
/// hosts that were dropped.
pub fn prune(conn: &mut Connection, peers: &[String], limit: Limit) -> Result<Vec<String>> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut dropped = Vec::new();
    while let Some(name) = forget_installed(&tx, peers)? {
        let h = host(&tx)?;
        let allowed = (h.rows.max(0) as u64 * limit.percent / 100).max(limit.floor);
        if h.changed.max(0) as u64 <= allowed {
            break;
        }
        tx.execute(
            "UPDATE replication_peers SET retained=NULL WHERE name=?1",
            [&name],
        )?;
        dropped.push(name);
    }
    tx.commit()?;
    Ok(dropped)
}

/// Returns the host furthest behind, or None if no records are kept.
fn forget_installed(conn: &Connection, peers: &[String]) -> Result<Option<String>> {
    let h = host(conn)?;
    let oldest = known(conn)?
        .into_iter()
        .filter(|k| peers.contains(&k.name))
        .filter_map(|k| k.retained.map(|r| (r, k.name)))
        .min();
    let target = oldest.as_ref().map_or(h.sequence, |o| o.0);
    if target > h.pruned {
        conn.execute("DELETE FROM change_log WHERE sequence<=?1", [target])?;
        conn.execute("UPDATE replication_state SET pruned=?1", [target])?;
    }
    Ok(oldest.map(|o| o.1))
}
