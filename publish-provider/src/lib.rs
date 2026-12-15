//! Private hard-link publication capability and typed shared-RAM HTTP adapter.
pub mod abi;
pub mod config;
mod fs;
pub mod path;
pub mod roots;
pub mod server;
pub use fs::{Locked, Outcome, State, Unknown};
