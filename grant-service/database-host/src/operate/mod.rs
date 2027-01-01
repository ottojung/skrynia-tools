//! Operator commands. They change the host's recorded role; the running
//! provider notices within a second and acts on it.
use skrynia_grant_replication::store::{self, Host, Known, Role};
use std::path::Path;

mod check;
mod lead;
mod show;
mod time;
mod verify;

pub use check::check;
pub use lead::{resume, takeover};
use show::show;
use time::{ago, began};
pub use verify::verify;

type Outcome<T = ()> = Result<T, Box<dyn std::error::Error>>;
pub const STOPPED: &str = "--others-are-stopped";

/// A provider holds this lock while it runs. Ask before opening SQLite here.
fn running(db: &Path) -> Outcome<bool> {
    Ok(std::fs::File::open(db)?.try_lock_shared().is_err())
}

/// Print the host's state.
fn load(db: &Path) -> Outcome<(rusqlite::Connection, Host, Vec<Known>, bool)> {
    let running = running(db)?;
    let conn = store::open(db).map_err(|e| e.to_string())?;
    let h = store::host(&conn).map_err(|e| e.to_string())?;
    let known = store::known(&conn).map_err(|e| e.to_string())?;
    show(&h, &known, running);
    Ok((conn, h, known, running))
}

/// Orders are for the provider that runs now, not for a later one. It may
/// have been started a moment ago.
fn command(db: &Path) -> Outcome<(rusqlite::Connection, Host, Vec<Known>)> {
    for _ in 0..20 {
        if running(db)? {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let (conn, h, known, running) = load(db)?;
    if !running {
        return Err("nothing changed. Start the provider first, then repeat".into());
    }
    Ok((conn, h, known))
}

pub fn status(db: &Path) -> Outcome {
    load(db).map(drop)
}

pub fn switch(db: &Path, to: &str) -> Outcome {
    let (conn, h, known) = command(db)?;
    store::hand_over(&conn, to).map_err(|e| e.to_string())?;
    let position = known.iter().find(|k| k.name == to).and_then(|k| k.sequence);
    println!(
        "Handing over to {to}, which lacks {} changes. When its status says leader, start its kernel and move the public address there. To call this off, run resume here.",
        h.sequence - position.unwrap_or(0)
    );
    Ok(())
}
