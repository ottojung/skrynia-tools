//! Shared cooperative disk/RAM program repository.
use super::{abi, alloc, code};
mod cache;
mod disk;
mod identity;
mod ram;
pub use identity::{ERR_ID, ID_LEN, path, read_id};

pub const ID_AT: u64 = alloc::META_END;
pub const LEN_AT: u64 = ID_AT + ID_LEN as u64;
pub const STATE_AT: u64 = LEN_AT + 4;
pub const CODE_AT: u64 = STATE_AT + 11;
pub const CACHE_END: u64 = CODE_AT + code::MAX_CODE as u64;
pub const INVALID: i32 = 0;
pub const VALID: i32 = 1;

pub fn ensure(fd: i32) -> Result<(), i32> {
    alloc::ensure_to(fd, CACHE_END)
}

pub fn load(fd: i32, slot: u64, id: &[u8; ID_LEN]) -> Result<Vec<u8>, i32> {
    match alloc::lease(fd, slot) {
        0 => {
            let result = locked_load(fd, id);
            alloc::unlease(fd, slot);
            result
        }
        n if n < 0 => Err(n),
        _ => disk::disk_read(id),
    }
}

fn locked_load(fd: i32, id: &[u8; ID_LEN]) -> Result<Vec<u8>, i32> {
    let mut ram = ram::Ram::new(fd);
    if let Some(bytes) = cache::cache_read(&mut ram, id)? {
        return Ok(bytes);
    }
    // Hold the same lease from lookup through publication; a stale
    // disk snapshot must never be inserted after a management mutation.
    let bytes = disk::disk_read(id)?;
    cache::cache_fill(&mut ram, id, &bytes)?;
    Ok(bytes)
}
