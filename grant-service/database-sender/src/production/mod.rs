use super::{Config, Error, Sender};
use skrynia_grant_database::Metadata;
use skrynia_sqlite_provider::Database;
use webpush_sender::{clock::Clock, push::HttpsTransport};

mod system;
use system::{OsClock, OsResolver, OsRng};

/// One supervised provider worker; owns no SQL transaction during network I/O.
pub fn run(database: Database, cfg: Config, poll: u64) -> Result<(), Error> {
    if !cfg.validate() || poll == 0 {
        return Err(Error::Configuration);
    }
    let metadata = Metadata::new(database);
    let transport = HttpsTransport::production();
    let sender = Sender {
        metadata: &metadata,
        cfg: &cfg,
        resolver: &OsResolver,
        transport: &transport,
        rng: &OsRng,
        clock: &OsClock,
    };
    loop {
        let report = sender.run_once()?;
        if report.due != 0 {
            println!("webpush: {report:?}");
        }
        OsClock.sleep_ms(poll);
    }
}
