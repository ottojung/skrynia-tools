//! Reusable userland scratch regions in the same arena as the code cache.
//! Call claim under the repository lease; release does not need that lease.
use super::{EIO, HEAP_AT, INITIAL_END, Memory, cell};
mod append;
mod block;
mod claim;
mod release;

pub const FREE: u8 = 0;
pub const PREPARING: u8 = 1;
pub const READY: u8 = 2;
pub const ACTIVE: u8 = 3;
pub const COMPLETE: u8 = 4;
pub const ABANDONED: u8 = 5;
const RETIRED: u8 = 6;
pub const HEADER: usize = 9;
const HEAD_AT: u64 = 105;
const META: u64 = 16;

pub trait ScratchMemory: Memory {
    fn cas(&mut self, at: u64, expected: u8, desired: u8) -> Result<u8, i32>;
}

#[derive(Debug, PartialEq, Eq)]
pub struct Claim {
    pub base: u64,
    pub generation: u64,
    pub capacity: u64,
}

pub use claim::claim;
pub use release::{ready, release};
