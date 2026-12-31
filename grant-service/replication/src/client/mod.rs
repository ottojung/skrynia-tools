//! Talks to the other hosts, and performs one copy.
use crate::{
    Result,
    apply::{self, Wanted},
    batch::{self, Header, Request},
    config::Peer,
    server::{NAME, Seen, Shared, Status},
    store::{self, Role},
};
use reqwest::blocking::Client;
use std::time::Duration;

mod copy;
mod judge;
mod status;

pub use judge::{Verdict, judge, outranked};

pub struct Peers {
    http: Client,
}

impl Peers {
    pub fn new() -> Result<Self> {
        Ok(Self {
            http: Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                // Less than the server allows, so that none closes while used.
                .pool_idle_timeout(Duration::from_secs(45))
                .connect_timeout(Duration::from_secs(5))
                // For each read, so it finds a stalled host during any copy.
                .timeout(Duration::from_secs(60))
                .build()?,
        })
    }
}

/// The host to copy from: the leader with the newest term. One that waits
/// for its operator may have been replaced.
pub fn leader(seen: &[(Peer, Status)], term: i64) -> Option<&(Peer, Status)> {
    seen.iter()
        .filter(|(_, s)| s.role == Role::Leader && s.term >= term)
        .filter(|(_, s)| s.serving || s.handover.is_some())
        .max_by_key(|(_, s)| s.term)
}
