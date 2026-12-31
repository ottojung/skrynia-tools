use super::*;

/// Copy once from the leader, or lead if it hands over to this host. The
/// result says whether anything was copied.
pub(super) fn step(
    conn: &mut rusqlite::Connection,
    shared: &Shared,
    peers: &Peers,
) -> Result<bool> {
    let h = store::host(conn)?;
    if h.role == Role::Leader {
        restart();
    }
    let (seen, _) = peers.all(shared);
    let (peer, s) = leader(&seen, h.term).ok_or("no leader answers")?;
    if (s.term, s.sequence) != (h.term, h.sequence) {
        return Ok(peers.copy(shared, peer, s)?.is_some());
    }
    if s.handover.as_deref() == Some(&shared.config.name) {
        let term = store::lead(conn, Role::Replica)?;
        eprintln!("took over from {} in term {}", s.name, store::round(term));
        restart();
    }
    Ok(false)
}
