//! Background workers share the provider's database handle and lifecycle.
use skrynia_grant_database::{Metadata, reclaim::Reclaimer};
use skrynia_grant_database_sender::{Config, production};
use skrynia_sqlite_provider::Database;
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

type Error = Box<dyn std::error::Error>;

fn setting(name: &str, default: u64) -> Result<u64, Error> {
    match std::env::var(name) {
        Ok(value) => Ok(value.parse()?),
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(e) => Err(e.into()),
    }
}

pub fn start(database: Database, versions: PathBuf) -> Result<(), Error> {
    let mut collector = Reclaimer::new(Metadata::new(database.clone()), versions)
        .map_err(|_| "invalid reclamation configuration")?;
    let subject = std::env::var("SKRYNIA_PUSH_SUBJECT")?;
    let push = if subject == "disabled" {
        None
    } else {
        let topic = hex::decode(std::env::var("SKRYNIA_PUSH_TOPIC_HEX")?)?
            .try_into()
            .map_err(|_| "push topic must have 16 bytes")?;
        let cfg = Config {
            vapid_subject: subject,
            topic,
            ttl_secs: setting("SKRYNIA_PUSH_TTL", 3600)?.try_into()?,
            max_attempts: setting("SKRYNIA_PUSH_MAX_ATTEMPTS", 10)?.try_into()?,
            batch: setting("SKRYNIA_PUSH_BATCH", 100)?.try_into()?,
        };
        let poll = setting("SKRYNIA_PUSH_POLL_MS", 1000)?;
        if !cfg.validate() || poll == 0 {
            return Err("invalid push configuration".into());
        }
        Some((cfg, poll))
    };
    // A fatal worker error or panic terminates the provider; restart the pair.
    fn supervise(name: &str, run: impl FnOnce() + std::panic::UnwindSafe) {
        if std::panic::catch_unwind(run).is_err() {
            eprintln!("{name} panicked");
        } else {
            eprintln!("{name} stopped");
        }
        std::process::exit(1);
    }
    std::thread::Builder::new()
        .name("reclaimer".into())
        .spawn(move || {
            supervise(
                "reclaimer",
                std::panic::AssertUnwindSafe(move || {
                    loop {
                        let now = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .expect("system clock")
                            .as_millis()
                            .try_into()
                            .expect("system clock range");
                        if collector.tick(now, 100).is_err() {
                            eprintln!("reclaimer failed");
                            std::process::exit(1);
                        }
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }),
            )
        })?;
    if let Some((cfg, poll)) = push {
        std::thread::Builder::new()
            .name("webpush".into())
            .spawn(move || {
                supervise(
                    "webpush",
                    std::panic::AssertUnwindSafe(move || {
                        if production::run(database, cfg, poll).is_err() {
                            eprintln!("webpush worker failed");
                            std::process::exit(1);
                        }
                    }),
                )
            })?;
    }
    Ok(())
}
