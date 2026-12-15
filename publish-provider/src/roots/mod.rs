//! Disjoint operator-owned roots; the source root is never served.
mod check;
mod directory;
mod mounts;
mod open;
pub use open::{open, open_publication};

use std::os::fd::OwnedFd;

pub struct PublicationRoots {
    pub disk: OwnedFd,
    pub nginx: OwnedFd,
    pub staging: OwnedFd,
}

/// The HTTP ticket adapter has an additional mailbox root. The native
/// publication capability needs only PublicationRoots.
pub struct Roots {
    pub requests: OwnedFd,
    pub publication: PublicationRoots,
}
