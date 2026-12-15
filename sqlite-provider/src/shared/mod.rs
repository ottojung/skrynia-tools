//! Cooperative shared-RAM SQL call buffer. A generation is unique per
//! allocation. Only READY is eligible for a provider to execute.
pub const FREE: u8 = 0;
pub const PREPARING: u8 = 1;
pub const READY: u8 = 2;
pub const ACTIVE: u8 = 3;
pub const COMPLETE: u8 = 4;
pub const ABANDONED: u8 = 5;
pub const HEADER: usize = 9; // state byte, then u64 generation

#[cfg(all(feature = "remote-ffi", not(target_arch = "wasm32")))]
mod execute;
#[cfg(all(feature = "remote-ffi", not(target_arch = "wasm32")))]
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
