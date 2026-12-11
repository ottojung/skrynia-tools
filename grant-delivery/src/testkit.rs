//! Integration-test helpers for coordinator-owned harnesses. No sockets, no
//! DNS, no production transport construction: callers inject fake capabilities
//! and run the real sender against an actual guest-produced snapshot.
use crate::{GrantSenderConfig, ReceiptStore, Sender, parse_state};
use std::path::Path;
use webpush_sender::{Result, clock::Clock, push::PushTransport, sub::Resolver};

pub struct FixedClock(pub u64);
impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        self.0
    }
    fn sleep_ms(&self, _: u64) {}
}

pub struct FixedRng(pub u8);
impl webpush_sender::push::Rng for FixedRng {
    fn fill(&self, out: &mut [u8]) {
        for b in out {
            *b = self.0.max(1);
        }
    }
}

/// Run one real sender cycle over an existing guest snapshot and receipt dir.
/// The snapshot is read but never mutated; receipts are real files.
pub fn run_once<R: Resolver, T: PushTransport>(
    cfg: &GrantSenderConfig,
    resolver: &R,
    transport: &T,
    now_ms: u64,
    rng_fill: u8,
) -> Result<crate::Report> {
    let bytes = std::fs::read(&cfg.push_state)
        .map_err(|_| webpush_sender::Error::Config("grant-state-io"))?;
    parse_state(&bytes)?;
    let store = ReceiptStore::open(cfg.receipt_dir.clone())?;
    let sender = Sender {
        cfg,
        resolver,
        transport,
        rng: &FixedRng(rng_fill),
        clock: &FixedClock(now_ms),
    };
    sender.run_once(&store)
}

/// Read receipts from a directory using the same strict parser as the sender.
pub fn list_receipts(dir: &Path) -> Result<Vec<crate::Receipt>> {
    let store = ReceiptStore::open(dir.to_path_buf())?;
    Ok(store.list()?.into_iter().map(|(_, r)| r).collect())
}
