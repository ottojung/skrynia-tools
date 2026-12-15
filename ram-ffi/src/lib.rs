//! Userland shared-RAM exchange for synchronous typed FFI.
//! The provider validates its own protocol limits before calling execute.
pub use skrynia_program_repository::cache::scratch::{
    ABANDONED, ACTIVE, COMPLETE, FREE, HEADER, PREPARING, READY,
};

#[cfg(not(target_arch = "wasm32"))]
mod execute;
#[cfg(target_arch = "wasm32")]
pub mod guest;
#[cfg(not(target_arch = "wasm32"))]
pub use execute::call;

pub fn span(length: usize, capacity: usize) -> Result<usize, &'static str> {
    HEADER
        .checked_add(length)
        .and_then(|n| n.checked_add(capacity))
        .ok_or("FFI range overflow")
}
