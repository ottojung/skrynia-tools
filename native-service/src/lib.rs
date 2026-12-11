//! Generic callback SDK for ordinary Skrynia guests.
//!
//! The shared grant guest consumes `cap`, `mlock` and `cb_guest::{cap,fd}`.
//! The callback adapters use the evaluator-supplied `p0.invoke` transport in
//! `gateway::{codes,ops,stream,Transport}`. No namespace registry, old service
//! protocol or application entrypoint is part of this crate.

pub mod cap;
#[cfg(all(target_arch = "wasm32", feature = "cb-io"))]
pub mod cb_guest;
pub mod gateway;
pub mod mlock;

pub use mlock::{MutLock, NoLock};
