use super::*;

/// Turn an empty, freshly initialized database into a replica's.
pub fn make_replica(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "BEGIN IMMEDIATE;
        UPDATE replication_host SET role='replica',term=0,cleared=0,handover=NULL;
        DELETE FROM replication_terms;
        COMMIT;",
    )?;
    Ok(())
}

/// The provider starts. Only a restart in place keeps the operator's
/// permission to serve: it was given to the process that then ran, and may
/// no longer be true when another one starts.
pub fn start(conn: &Connection, in_place: bool) -> Result<()> {
    conn.execute(
        "UPDATE replication_host SET serving=0,cleared=cleared AND ?1",
        [in_place],
    )?;
    Ok(())
}

/// Consume the permission to serve. A later restart must check again.
pub fn start_serving(conn: &Connection) -> Result<()> {
    conn.execute("UPDATE replication_host SET cleared=0,serving=1", [])?;
    Ok(())
}

/// This host held everything its leader had at this time.
pub fn complete(conn: &Connection, at: i64) -> Result<()> {
    conn.execute(
        "UPDATE replication_host SET complete_at=?1
        WHERE complete_at IS NULL OR complete_at NOT BETWEEN ?1-15000 AND ?1",
        [at],
    )?;
    Ok(())
}

/// Another host leads a newer term. The position is kept in the old term.
/// Does nothing if this host began another term in the meantime.
pub fn follow(conn: &Connection, term: i64) -> Result<()> {
    conn.execute(
        "UPDATE replication_host SET role='replica',cleared=0,serving=0,handover=NULL WHERE term=?1",
        [term],
    )?;
    Ok(())
}

/// A copy that was cut short by a change of leader left files that no row
/// names. Only a replica may still need them.
pub fn discard_fetched(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "INSERT INTO retired_versions(version) SELECT version FROM replication_files f
        WHERE NOT EXISTS(SELECT 1 FROM objects WHERE version=f.version)
        AND NOT EXISTS(SELECT 1 FROM publications WHERE version=f.version)
        ON CONFLICT(version) DO NOTHING",
        [],
    )?;
    tx.execute("DELETE FROM replication_files", [])?;
    Ok(tx.commit()?)
}
