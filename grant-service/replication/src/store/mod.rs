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
pub use lead::lead;
pub use peers::{Known, known, retain, saw};
pub use prune::prune;
pub use role::Role;
pub use state::{discard_fetched, follow, make_replica, start, start_serving};
pub use switch::hand_over;
pub use terms::terms;
