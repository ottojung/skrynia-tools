//! Trusted local delivery for grant-scoped push subscriptions.
//!
//! The grant service is the only writer of its authoritative snapshot. This
//! crate reads the published nested `push` state, delivers generic wake-ups,
//! and appends immutable receipts that the guest folds in its own durable
//! transaction. It adds no public sender operation.
pub mod config;
pub mod deliver;
pub mod external;
pub mod receipt;
pub mod run;
pub mod snapshot;
pub mod store;
pub mod vapid;

pub mod testkit;

#[cfg(test)]
mod tests;

pub use config::GrantSenderConfig;
pub use deliver::{Delivery, backoff, deliver};
pub use external::{Fixture, OPT_IN, due_record, opt_in, parse_fixture, sha256_hex, valid_fixture};
pub use receipt::{Outcome, Receipt, name as receipt_name, parse as parse_receipt, record_hash, valid as valid_receipt};
pub use run::{Applied, Report, Sender, apply, due};
pub use snapshot::{Keys, Pending, PushConfig, PushSnapshot, Record, StateFile, Vapid, parse as parse_state, valid as valid_state};
pub use store::{Lock, ReceiptStore, write_receipt};
pub use vapid::key as vapid_key;
