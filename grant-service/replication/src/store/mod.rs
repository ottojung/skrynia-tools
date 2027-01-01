//! Host-local replication state: role, term, position and other hosts.
use crate::{Result, config::Limit};
use rusqlite::{Connection, TransactionBehavior, params};

mod connect;
mod host;
mod lead;
mod peers;
mod prune;
mod role;
mod state;
mod switch;
mod terms;

pub use connect::{now, open};
pub use host::{Host, host};
pub use lead::{lead, outrank};
pub use peers::{Known, asked, expect, forget_peers, known, met, retain, saw};
pub use prune::prune;
pub use role::Role;
pub use state::{complete, discard, discard_fetched, follow, make_replica, start, start_serving};
pub use switch::{give, hand_over};
pub use terms::terms;
