//! Direct-ABI guest helpers for ordinary Skrynia programs.
//!
//! Every helper calls the fixed `skrynia_v3_3` imports against the caller's
//! own private memory; there is no callback transport, gateway, selector, or
//! injected import. `cap` holds the capability traits, `direct` the shared
//! disk, lock, random and transport-fd adapters, and `mlock` the lock trait.

pub mod cap;
pub mod direct;
pub mod mlock;

pub use mlock::{MutLock, NoLock};
