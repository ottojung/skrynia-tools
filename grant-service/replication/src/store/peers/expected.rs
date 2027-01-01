use super::*;

/// Name the configured hosts, so that one that never connects is missed.
pub fn expect(conn: &mut Connection, names: &[String]) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute("DELETE FROM replication_peers WHERE term IS NULL", [])?;
    for name in names {
        tx.execute(
            "INSERT INTO replication_peers(name) VALUES(?1) ON CONFLICT DO NOTHING",
            [name],
        )?;
    }
    Ok(tx.commit()?)
}

/// The hosts that this one has been in contact with. Only they may lead.
pub fn met(conn: &Connection) -> Result<Vec<Known>> {
    let mut all = known(conn)?;
    all.retain(|k| k.term.is_some());
    Ok(all)
}
