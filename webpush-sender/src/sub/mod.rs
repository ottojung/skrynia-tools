//! Parse sender-scoped subscription material and validate endpoints.
mod endpoint;
mod host;
mod ip;
mod subscription;

pub use endpoint::{Resolver, Target, validate_url};
pub use subscription::Subscription;

pub(crate) use host::parse as parse_authority;
pub(crate) use ip::is_global;

#[cfg(test)]
mod tests;

pub(super) use super::error::{Error, IoFailure, Result};
