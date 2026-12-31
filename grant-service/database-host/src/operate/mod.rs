//! Operator commands. They change the host's recorded role; the running
//! provider notices within a second and acts on it.
use skrynia_grant_replication::store::{self, Host, Known, Role};
use std::path::Path;

mod show;
mod takeover;

use show::{ago, show};
pub use takeover::takeover;

type Outcome = Result<(), Box<dyn std::error::Error>>;
pub const STOPPED: &str = "--others-are-stopped";

/// Print the host's state before acting on it.
fn load(db: &Path) -> Result<(rusqlite::Connection, Host, Vec<Known>), Box<dyn std::error::Error>> {
    let conn = store::open(db).map_err(|e| e.to_string())?;
    let h = store::host(&conn).map_err(|e| e.to_string())?;
    let known = store::known(&conn).map_err(|e| e.to_string())?;
    show(&h, &known);
    Ok((conn, h, known))
}

pub fn status(db: &Path) -> Outcome {
    load(db).map(drop)
}

pub fn resume(db: &Path, confirmed: bool) -> Outcome {
    let (mut conn, h, _) = load(db)?;
    if h.role != Role::Leader {
        return Err("this host is a replica; see takeover".into());
    }
    if !confirmed {
        return Err(format!("nothing changed. Make sure that no other host has taken over, then repeat with {STOPPED}").into());
    }
    let term = store::lead(&mut conn, Role::Leader).map_err(|e| e.to_string())?;
    println!("This host leads term {}.", store::round(term));
    Ok(())
}

pub fn switch(db: &Path, to: &str) -> Outcome {
    let (conn, _, _) = load(db)?;
    store::hand_over(&conn, to).map_err(|e| e.to_string())?;
    println!(
        "Handing over to {to}. When its status says leader, start its kernel and move the public address there."
    );
    Ok(())
}
