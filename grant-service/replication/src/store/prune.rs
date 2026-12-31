use super::*;
use std::time::Instant;

/// Records deleted at once. Requests wait while a transaction runs.
const PART: usize = 5000;

/// Drop log records every host has. Past the limit, stop keeping them for
/// the host furthest behind; it is brought back by a full pass. Returns the
/// hosts that were dropped.
pub fn prune(conn: &mut Connection, peers: &[String], limit: Limit) -> Result<Vec<String>> {
    let mut dropped = Vec::new();
    while let Some(name) = forget_installed(conn, peers)? {
        let h = host(conn)?;
        let allowed = (h.rows.max(0) as u64 * limit.percent / 100).max(limit.floor);
        if h.changed.max(0) as u64 <= allowed {
            break;
        }
        conn.execute(
            "UPDATE replication_peers SET retained=NULL WHERE name=?1",
            [&name],
        )?;
        dropped.push(name);
    }
    Ok(dropped)
}

/// Returns the host furthest behind, or None if no records are kept.
fn forget_installed(conn: &mut Connection, peers: &[String]) -> Result<Option<String>> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let oldest = known(&tx)?
        .into_iter()
        .filter(|k| peers.contains(&k.name))
        .filter_map(|k| k.retained.map(|r| (r, k.name)))
        .min();
    let target = oldest.as_ref().map_or(i64::MAX, |o| o.0);
    // First, so that no host is told that the deleted records are all there.
    tx.execute(
        "UPDATE replication_state SET pruned=min(sequence,?1) WHERE pruned<min(sequence,?1)",
        [target],
    )?;
    tx.commit()?;
    // Also what an earlier run did not finish.
    let part = "DELETE FROM change_log WHERE sequence IN (SELECT sequence FROM change_log
        WHERE sequence<=(SELECT pruned FROM replication_state) ORDER BY sequence LIMIT ?1)";
    loop {
        let begun = Instant::now();
        if conn.execute(part, [PART])? < PART {
            break;
        }
        // Requests are served at least half of the time.
        std::thread::sleep(begun.elapsed());
    }
    Ok(oldest.map(|o| o.1))
}
