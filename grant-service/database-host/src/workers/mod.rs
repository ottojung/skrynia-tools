//! Background workers share the provider's database handle and lifecycle.
use skrynia_grant_database::{Metadata, reclaim::Reclaimer};
use skrynia_grant_database_sender::{Config, production};
use skrynia_sqlite_provider::Database;
use std::path::PathBuf;

mod push;
mod reclaimer;
type Error = Box<dyn std::error::Error>;
/// All configuration is checked before the first worker starts.
pub fn start(database: Database, versions: PathBuf) -> Result<(), Error> {
    let collector = Reclaimer::new(Metadata::new(database.clone()), versions)
        .map_err(|_| "invalid reclamation configuration")?;
    let push = push::configuration()?;
    supervise("reclaimer", move || reclaimer::run(collector))?;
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
