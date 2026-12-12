//! Shared direct-ABI helpers: bulk transport I/O, disk, CAS locks, random.
//!
//! All offsets are `u64` into this instance's private linear memory. A fresh
//! descriptor may never alias the invocation transport handles. Only
//! `ENOENT` means absence; every other negative status is a hard failure.
//! Lock bytes are caller-chosen: byte 0 is reserved for the grant service,
//! byte 80 is the registry lease (see `skrynia-program-repository`).
pub mod abi;
mod disk;
#[cfg(not(target_arch = "wasm32"))]
pub mod fake;
mod input;
mod io;
mod lock;
mod random;
pub use disk::{Disk, Reader, Staged, publish_staged};
pub use input::InputReader;
pub use io::{read_all, write_all};
pub use lock::Lock;
pub use random::{Random, fill};

pub const ENOENT: i32 = -8;
pub const EINVAL: i32 = -3;
pub const NOT_OWNER: i32 = -4;
pub const EIO: i32 = -5;
pub const ERANGE: i32 = -6;

pub fn is_missing(code: i32) -> bool {
    code == ENOENT
}

fn status(raw: i32) -> Result<(), i32> {
    if raw < 0 { Err(raw) } else { Ok(()) }
}

fn count(raw: i64) -> Result<usize, i32> {
    if raw < 0 {
        Err(i32::try_from(raw).unwrap_or(EIO))
    } else {
        usize::try_from(raw).map_err(|_| EIO)
    }
}

fn ptr(bytes: &[u8]) -> u64 {
    bytes.as_ptr() as u64
}

fn mut_ptr(bytes: &mut [u8]) -> u64 {
    bytes.as_mut_ptr() as u64
}

pub fn hex(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|&x| [H[(x >> 4) as usize], H[(x & 15) as usize]])
        .map(char::from)
        .collect()
}

#[cfg(test)]
mod tests;
