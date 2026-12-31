//! Talks to the other hosts, and performs one copy.
use crate::{
    Result,
    apply::{self, Wanted},
    batch::{Header, Request},
    config::Peer,
    server::{NAME, Seen, Shared, Status},
    store::{self, Role},
};
use reqwest::blocking::Client;
use std::time::Duration;

mod copy;
mod status;
pub struct Peers {
    http: Client,
}

impl Peers {
    pub fn new() -> Result<Self> {
        Ok(Self {
            http: Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(5))
                .timeout(None)
                .build()?,
        })
    }
}

/// The host to copy from: the leader with the newest term.
pub fn leader(seen: &[(Peer, Status)], term: i64) -> Option<&(Peer, Status)> {
    seen.iter()
        .filter(|(_, s)| s.role == Role::Leader && s.term >= term)
        .max_by_key(|(_, s)| s.term)
}
