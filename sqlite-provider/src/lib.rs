//! Portable SQL batch protocol and the operator-side SQLite implementation.
pub const MAX_FRAME: usize = 8 * 1024 * 1024;
mod wire;
pub use wire::*;

#[cfg(not(target_arch = "wasm32"))]
mod database;
#[cfg(not(target_arch = "wasm32"))]
pub use database::{Database, Failure};

#[cfg(all(feature = "kernel-ffi", not(target_arch = "wasm32")))]
mod kernel;
#[cfg(all(feature = "kernel-ffi", not(target_arch = "wasm32")))]
pub use kernel::sql_batch;

#[cfg(target_arch = "wasm32")]
mod guest;
#[cfg(target_arch = "wasm32")]
pub use guest::transact;

mod publication_wire;
pub use publication_wire::{PublicationAction, PublicationBatch};

#[cfg(target_arch = "wasm32")]
pub use guest::publish;

#[cfg(all(feature = "publication-ffi", not(target_arch = "wasm32")))]
mod publication;
#[cfg(all(feature = "publication-ffi", not(target_arch = "wasm32")))]
pub use publication::sql_publication;

#[cfg(all(feature = "remote-ffi", not(target_arch = "wasm32")))]
pub mod remote;
pub mod shared;
