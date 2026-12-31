use super::*;

/// While serving, notice a newer leader or a planned switch.
pub fn watch(shared: Arc<Shared>, stop: Arc<tokio::sync::Notify>) {
    std::thread::spawn(move || {
        loop {
            match switching(&shared) {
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

fn switching(shared: &Shared) -> Result<bool> {
    let conn = store::open(&shared.database)?;
    let h = store::host(&conn)?;
    if h.handover.is_some() {
        return Ok(true);
    }
    let (seen, _) = Peers::new()?.all(shared);
    if h.role == Role::Replica || seen.iter().any(|(_, s)| s.term > h.term) {
        store::follow(&conn)?;
        superseded();
    }
    Ok(false)
}
