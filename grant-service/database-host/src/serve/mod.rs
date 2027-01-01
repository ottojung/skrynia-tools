use crate::{Local, replicate};
use skrynia_grant_database::Metadata;
use skrynia_grant_replication::config::Config;
use skrynia_sqlite_provider::{Database, remote};
use std::path::Path;

mod listen;
mod open;
mod paths;
mod stop;

pub use open::{open_existing, validate_vapid};
use paths::Paths;
use stop::Stop;

type Error = Box<dyn std::error::Error>;

pub fn run() -> Result<(), Error> {
    let stop = Stop::on_signal()?;
    let paths = Paths::from_env()?;
    paths.check_separation()?;
    let _exclusive = open::lock(&paths.database)?;
    let database = open_existing(&paths.database)?;
    let config = Config::from_env().map_err(|e| e.to_string())?;
    let push = crate::push_configuration()?;
    let (ram, local) = paths.open()?;
    // A replica waits here until it leads. A leader with other hosts first
    // checks that none of them has taken over.
    let shared = replicate::before_serving(config, &local, &database).map_err(|e| e.to_string())?;
    let metadata = Metadata::new(database.clone());
    metadata
        .staging_budget()
        .map_err(|_| "invalid staging budget")?;
    // A deliberately revoked root is valid. Serving public reads must not
    // recreate it or require an operator to issue new credentials.
    metadata.local_root().map_err(|_| "invalid grant schema")?;
    validate_vapid(&metadata)?;
    let app = remote::router(ram, database.clone(), local.links.clone());
    let serving = listen::listen(app, database, local, shared, push, &stop);
    tokio::runtime::Runtime::new()?.block_on(serving)?;
    if stop.asked() {
        return Ok(());
    }
    // A planned switch ended serving. The next start hands over.
    replicate::restart()
}
