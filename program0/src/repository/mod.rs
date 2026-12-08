//! Shared cooperative disk/RAM program repository.
use super::{abi, alloc, code};
mod cache;
mod disk;
mod identity;
mod ram;
pub use identity::{ERR_ID, read_id};
pub use skrynia_program_repository::{
    CACHE_END, CODE_AT, ID_AT, ID_LEN, INVALID, LEN_AT, STATE_AT, VALID, path,
};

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
