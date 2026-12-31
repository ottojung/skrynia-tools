use super::*;

/// Copy once from the leader, or lead if it hands over to this host. The
/// result says whether anything was copied.
pub(super) fn step(
    conn: &mut rusqlite::Connection,
    shared: &Shared,
    peers: &Peers,
    failures: &mut u32,
) -> Result<bool> {
    let h = store::host(conn)?;
    if h.role == Role::Leader {
        restart();
    }
    let asked = store::now();
    let (seen, failed) = peers.all(shared);
    let none = || format!("no other host is serving. {}", failed.join("; "));
    let (peer, s) = leader(&seen, h.term).ok_or_else(none)?;
    if (s.term, s.sequence) != (h.term, h.sequence) {
        *failures += 1;
        let copied = peers.copy(shared, peer, s)?.is_some();
        *failures = 0;
        store::complete(conn, asked)?;
        return Ok(copied);
    }
    store::complete(conn, asked)?;
    if s.handover.as_deref() == Some(&shared.config.name) {
        peers.claim(shared, peer, s)?;
        let term = store::lead(conn, Role::Replica)?;
        eprintln!("took over from {} in term {}", s.name, term);
        restart();
    }
    Ok(false)
}
