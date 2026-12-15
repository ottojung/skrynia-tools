//! Shared, per-ID executable cache. Callers hold the repository lease.
mod cell;
mod entry;
pub mod scratch;
mod store;
#[cfg(test)]
mod tests;
pub use store::{fill, invalidate, load};

const EIO: i32 = -5;
const HEAP_AT: u64 = 88;
const BUCKETS_AT: u64 = 128;
const BUCKETS: u64 = 256;
pub const INITIAL_END: u64 = BUCKETS_AT + BUCKETS * cell::WIDTH;
const HEADER: u64 = 56;

pub trait Memory {
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Result<(), i32>;
    fn write_at(&mut self, at: u64, bytes: &[u8]) -> Result<(), i32>;
    fn ensure_at_least(&mut self, end: u64) -> Result<(), i32>;
}
