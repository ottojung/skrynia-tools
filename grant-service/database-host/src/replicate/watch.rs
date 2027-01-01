use super::*;

/// While serving, notice a newer leader or a planned switch.
pub fn watch(shared: Arc<Shared>, stop: Arc<tokio::sync::Notify>) {
    std::thread::spawn(move || {
        let peers = Peers::new().expect("HTTP client");
        let mut trouble = Trouble::new("every other host can be reached again");
        loop {
            match switching(&shared, &peers, &mut trouble) {
                Ok(true) => break,
                Ok(false) => (),
                Err(e) => eprintln!("replication watch: {e}"),
            }
            std::thread::sleep(Duration::from_millis(shared.config.poll_ms));
        }
        // Let calls that are already running finish, but not for long.
        stop.notify_one();
        std::thread::sleep(Duration::from_secs(10));
        restart();
    });
}

fn switching(shared: &Shared, peers: &Peers, trouble: &mut Trouble) -> Result<bool> {
    let mut conn = store::open(&shared.database)?;
    let h = store::host(&conn)?;
    // Also a resume that came before the switch was noticed here.
    if h.role == Role::Leader && (h.handover.is_some() || h.cleared) {
        return Ok(true);
    }
    let terms = store::terms(&conn)?;
    let (seen, failed) = peers.all(shared);
    let why = "a restart here would wait, because a host cannot be reached.";
    trouble.note((!failed.is_empty()).then(|| format!("{why} {}", failed.join("; "))));
    let replaced = |s| judge(&h, &terms, s) == Verdict::Follow;
    if h.role == Role::Replica || seen.iter().any(|(_, s)| replaced(s)) {
        store::follow(&conn, h.term)?;
        superseded();
    } else if let Some((_, s)) = seen.iter().find(|(_, s)| outranked(&h, &terms, s)) {
        let term = store::outrank(&mut conn)?;
        eprintln!(
            "began term {term}, because {} waits in term {}",
            s.name, s.term
        );
    }
    Ok(false)
}
