//! Host-local replication state: role, term, position and other hosts.
use crate::{Result, config::Limit};
use rusqlite::{Connection, TransactionBehavior, params};

mod connect;
mod host;
mod lead;
mod peers;
mod prune;
mod role;
mod switch;
mod terms;

pub use connect::{make_replica, now, open, start_serving};
pub use host::{Host, host};
pub use lead::{follow, lead};
pub use peers::{Known, known, retain, saw};
pub use prune::prune;
pub use role::Role;
pub use switch::hand_over;
pub use terms::{round, terms};
