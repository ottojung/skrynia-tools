use super::*;
use std::{thread::sleep, time::Duration};

/// Begin a term and wait until the provider serves in it.
pub(super) fn serve(conn: &mut rusqlite::Connection, mut from: Role) -> Outcome<i64> {
    println!("Waiting for the provider to serve.");
    loop {
        let term = store::lead(conn, from).map_err(|e| e.to_string())?;
        if served(conn, term)? {
            return Ok(term);
        }
        // The provider was still starting and has dropped the permission.
        from = Role::Leader;
    }
}

fn served(conn: &rusqlite::Connection, term: i64) -> Outcome<bool> {
    for _ in 0..300 {
        sleep(Duration::from_millis(100));
        let h = store::host(conn).map_err(|e| e.to_string())?;
        if h.term != term {
            return Err("another host leads a newer term; see status".into());
        }
        if h.serving || !h.cleared {
            return Ok(h.serving);
        }
    }
    Err("this host now leads but does not serve yet; see status and the provider's log".into())
}
