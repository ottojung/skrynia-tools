//! Background workers share the provider's database handle and lifecycle.
use crate::Local;
use skrynia_grant_database::{Metadata, reclaim::Reclaimer};
use skrynia_grant_database_sender::{Config, production};
use skrynia_grant_replication::{links::Round, server::Shared};
use skrynia_sqlite_provider::Database;
use std::sync::Arc;

mod push;
mod reclaimer;
mod upkeep;
type Error = Box<dyn std::error::Error>;
/// All configuration is checked before the first worker starts.
pub fn start(database: Database, local: Local, shared: Option<Arc<Shared>>) -> Result<(), Error> {
    let collector = Reclaimer::new(Metadata::new(database.clone()), local.versions.clone())
        .map_err(|_| "invalid reclamation configuration")?;
    let upkeep = upkeep::Upkeep {
        metadata: Metadata::new(database.clone()),
        local,
        shared,
        round: Round::new(true),
    };
    let push = push::configuration()?;
    supervise("reclaimer", move || reclaimer::run(collector, upkeep))?;
    if let Some((cfg, poll)) = push {
        supervise("webpush", move || {
            if production::run(database, cfg, poll).is_err() {
                eprintln!("webpush worker failed");
            }
        })?;
    }
    Ok(())
}

/// A fatal worker error or panic terminates the provider; restart the pair.
fn supervise(name: &'static str, run: impl FnOnce() + Send + 'static) -> Result<(), Error> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
                Ok(()) => eprintln!("{name} stopped"),
                Err(_) => eprintln!("{name} panicked"),
            }
            std::process::exit(1);
        })?;
    Ok(())
}
