use super::*;

/// No other hosts are configured. If this host knows some, that may be an
/// oversight, and one of them may lead. Wait for the operator then.
pub fn alone(conn: &rusqlite::Connection, h: &store::Host) -> Result<()> {
    if h.role == Role::Replica {
        return Err("a replica needs SKRYNIA_REPLICATION_PEERS".into());
    }
    let known: Vec<_> = store::known(conn)?.into_iter().map(|k| k.name).collect();
    if known.is_empty() {
        return Ok(());
    }
    if !h.cleared {
        eprintln!(
            "not serving; see resume. SKRYNIA_REPLICATION_PEERS is not set, but this host knows {}",
            known.join(", ")
        );
    }
    while !store::host(conn)?.cleared {
        std::thread::sleep(Duration::from_millis(500));
    }
    store::forget_peers(conn, &[])
}
