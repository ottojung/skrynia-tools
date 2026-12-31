use super::*;

/// Wait until no other host can have taken over, or the operator says so.
/// During a handover this never returns: the other host's newer term ends it.
pub(super) fn wait(
    conn: &rusqlite::Connection,
    shared: &Shared,
    peers: &Peers,
    handover: Option<String>,
) -> Result<()> {
    let mut waiting = false;
    loop {
        let now = store::host(conn)?;
        if now.role == Role::Replica || now.handover != handover {
            restart();
        }
        if now.cleared && now.handover.is_none() {
            return Ok(());
        }
        let (seen, complete) = peers.all(shared);
        if seen.iter().any(|(_, s)| s.term > now.term) {
            store::follow(conn)?;
            restart();
        }
        if complete && now.handover.is_none() {
            return Ok(());
        }
        if !waiting && now.handover.is_none() {
            waiting = true;
            eprintln!(
                "not serving: another host does not answer and may have taken over; see resume"
            );
        }
        std::thread::sleep(Duration::from_millis(shared.config.poll_ms));
    }
}
