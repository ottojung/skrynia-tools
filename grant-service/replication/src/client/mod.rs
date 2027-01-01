//! Talks to the other hosts, and performs one copy.
use crate::{
    Result,
    apply::{self, Wanted},
    batch::{self, Header, Request},
    config::Peer,
    server::{Claim, NAME, Seen, Shared, Status},
    store::{self, Host, Role},
};
use reqwest::blocking::Client;
use std::time::Duration;

mod claim;
mod copy;
mod judge;
mod outranked;
mod reason;
mod status;

pub use judge::{Verdict, judge};
pub use outranked::outranked;
use reason::reason;

pub struct Peers {
    http: Client,
    patience: Duration,
}

impl Peers {
    pub fn new() -> Result<Self> {
        Self::patient(Duration::from_secs(60))
    }

    /// Give up on a host that is silent for this long.
    pub fn patient(patience: Duration) -> Result<Self> {
        let http = client(patience)?;
        Ok(Self { http, patience })
    }
}

fn client(patience: Duration) -> Result<Client> {
    Ok(Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        // Less than the server allows, so that none closes while used.
        .pool_idle_timeout(Duration::from_secs(5))
        .connect_timeout(Duration::from_secs(5))
        // For each read, so it finds a stalled host during any copy. The
        // timeout of a single request would limit its whole answer.
        .timeout(patience)
        .build()?)
}

/// The host to copy from: the leader with the newest term. One that waits
/// for its operator may have been replaced. One that hands over still counts
/// after it has given up its role, until the new leader has begun.
pub fn leader(seen: &[(Peer, Status)], term: i64) -> Option<&(Peer, Status)> {
    seen.iter()
        .filter(|(_, s)| s.term >= term)
        .filter(|(_, s)| (s.role == Role::Leader && s.serving) || s.handover.is_some())
        .max_by_key(|(_, s)| s.term)
}
