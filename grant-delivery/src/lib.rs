//! One generic outbound wake-up for a grant-scoped subscription.
//!
//! The caller owns authority, durable outbox selection and acknowledgement.
//! This library has no persistence, filesystem, process or public API.
pub mod config;
pub mod deliver;
mod request;
mod retry;
pub mod testkit;
mod types;
pub mod vapid;

pub use config::DeliveryPolicy;
pub use deliver::{Caps, Delivery, deliver};
pub use retry::backoff;
pub use types::{Keys, Pending, Record, Vapid};
pub use vapid::key as vapid_key;

#[cfg(test)]
mod tests;
