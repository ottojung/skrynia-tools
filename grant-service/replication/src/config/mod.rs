//! Environment configuration. Without peers the service runs alone.
use crate::Result;
use std::net::SocketAddr;

mod environment;
mod limit;
mod peer;

pub use limit::Limit;
use peer::valid_name;
pub use peer::{Peer, peers};

#[derive(Clone, Debug)]
pub struct Config {
    pub name: String,
    pub peers: Vec<Peer>,
    pub bind: SocketAddr,
    pub secret: String,
    pub poll_ms: u64,
    pub limit: Limit,
}

impl Config {
    pub fn names(&self) -> Vec<String> {
        self.peers.iter().map(|p| p.name.clone()).collect()
    }
}
