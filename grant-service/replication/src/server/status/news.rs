use super::*;
use std::time::{Duration, Instant};

/// Less than the other host waits for an answer.
const LONGEST: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(20);

/// Wait while a replica has everything and this host goes on leading. So a
/// change is copied at once, and an idle replica asks rarely.
pub(super) fn until_news(conn: &rusqlite::Connection, seen: &Seen) -> Result<()> {
    let begun = Instant::now();
    while begun.elapsed() < LONGEST {
        let h = store::host(conn)?;
        let leads = h.role == store::Role::Leader && h.serving && h.handover.is_none();
        if !leads || (h.term, h.sequence) != (seen.term, seen.sequence) {
            break;
        }
        std::thread::sleep(PAUSE);
    }
    Ok(())
}
