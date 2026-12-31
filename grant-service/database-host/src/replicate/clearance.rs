use super::*;

/// Wait until no other host can have taken over, or the operator says so.
/// During a handover this never returns: the other host's newer term ends it.
pub(super) fn wait(
    conn: &rusqlite::Connection,
    shared: &Shared,
    peers: &Peers,
    handover: Option<String>,
) -> Result<()> {
    let mut last = String::new();
    loop {
        let now = store::host(conn)?;
        if now.role == Role::Replica || now.handover != handover {
            restart();
        }
        if now.cleared && now.handover.is_none() {
            return Ok(());
        }
        let reasons = objections(conn, shared, peers, &now)?;
        if reasons.is_empty() && now.handover.is_none() {
            return Ok(());
        }
        let reasons = reasons.join("; ");
        if reasons != last && now.handover.is_none() {
            eprintln!("not serving; see resume. {reasons}");
        }
        last = reasons;
        std::thread::sleep(Duration::from_millis(shared.config.poll_ms));
    }
}

/// Why this host may not serve on its own word.
fn objections(
    conn: &rusqlite::Connection,
    shared: &Shared,
    peers: &Peers,
    now: &store::Host,
) -> Result<Vec<String>> {
    let terms = store::terms(conn)?;
    let (seen, mut reasons) = peers.all(shared);
    for (_, s) in &seen {
        match judge(now, &terms, s) {
            Verdict::Clear => (),
            Verdict::Follow => {
                store::follow(conn, now.term)?;
                restart();
            }
            Verdict::Rival => reasons.push(format!("{} has data this host lacks", s.name)),
        }
    }
    Ok(reasons)
}
