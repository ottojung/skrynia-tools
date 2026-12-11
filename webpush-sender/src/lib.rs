//! Generic WebPush delivery cryptography and transport used by grant-delivery.
#![forbid(unsafe_code)]

#[cfg(test)]
mod source_lints;

pub mod clock;
pub mod error {
    /// Failure categories stay distinct so a caller never turns an unsafe
    /// endpoint or malformed record into a silent retry storm.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Error {
        Config(&'static str),
        Wire(&'static str),
        Ssrf(&'static str),
        Crypto(&'static str),
        Transport(&'static str),
        Quota,
    }

    /// Marker for an injected capability's own failure (transport/DNS/clock).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct IoFailure;

    pub type Result<T> = core::result::Result<T, Error>;
}
pub mod push;
pub mod sub;
pub mod vapid;

pub use error::{Error, Result};

#[cfg(test)]
mod structure {
    #[test]
    fn canonical_lints_and_tree_bounds() {
        let root = std::env::current_dir().expect("cwd");
        super::source_lints::check(&root);
    }
}
