//! Cooperative shared-RAM SQL call buffer. A generation is unique per
//! allocation. Only READY is eligible for a provider to execute.
pub use skrynia_program_repository::cache::scratch::{
    ABANDONED, ACTIVE, COMPLETE, FREE, HEADER, PREPARING, READY,
};

#[cfg(all(feature = "kernel-ffi", not(target_arch = "wasm32")))]
mod execute;
#[cfg(all(feature = "kernel-ffi", not(target_arch = "wasm32")))]
pub use execute::call;

pub fn span(length: usize, capacity: usize) -> Result<usize, &'static str> {
    if length > crate::MAX_FRAME || !(128..=crate::MAX_FRAME).contains(&capacity) {
        return Err("SQL frame limit exceeded");
    }
    HEADER
        .checked_add(length)
        .and_then(|n| n.checked_add(capacity))
        .ok_or("SQL range overflow")
}
