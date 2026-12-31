use super::*;
use std::{path::PathBuf, sync::atomic::AtomicBool};

pub struct Shared {
    pub config: Config,
    pub database: PathBuf,
    pub versions: PathBuf,
    pub stage: PathBuf,
    /// Set once handover has stopped all writes on this host.
    pub drained: AtomicBool,
    pub holds: Holds,
    /// Called when another host is seen leading a newer term.
    pub superseded: fn(),
}

impl Shared {
    pub(super) fn known(&self, name: &str) -> std::result::Result<(), Failure> {
        if self.config.peers.iter().any(|p| p.name == name) {
            return Ok(());
        }
        Err((StatusCode::FORBIDDEN, "unknown host".into()))
    }
}
