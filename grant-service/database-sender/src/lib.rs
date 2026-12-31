//! Operator-only delivery from the SQLite outbox. No snapshot or receipt files.
use grant_delivery::*;
use skrynia_grant_database::{Delivery as Due, Executor, Metadata};
use skrynia_grant_push::{Outcome, Receipt, record_hash};
use webpush_sender::{
    clock::Clock,
    push::{PushTransport, Rng},
    sub::Resolver,
};

mod config;
mod convert;
mod outcome;
pub mod production;
mod sender;

pub use config::Config;
pub use outcome::{Error, Report};
pub use sender::Sender;
