//! Native application service client through public program invocation.
mod store;
mod transport;
mod types;
use super::wire::{ProgramId, native};
pub use types::{CreateResult, SkryniaClient, Store};
