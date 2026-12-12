//! Shared cooperative disk/RAM program repository.
use super::{abi, alloc, code};
mod disk;
mod identity;
mod ram;
pub use cache::INITIAL_END;
#[cfg(test)]
pub use identity::ERR_ID;
pub use identity::read_id;
use skrynia_program_repository::cache;
pub use skrynia_program_repository::{ID_LEN, path};

pub fn ensure(fd: i32) -> Result<(), i32> {
    alloc::ensure_to(fd, INITIAL_END)
}

pub fn load(fd: i32, slot: u64, id: &[u8; ID_LEN]) -> Result<Vec<u8>, i32> {
    match alloc::lease(fd, slot) {
        0 => {
            let result = locked_load(fd, id);
            if alloc::unlease(fd, slot) != alloc::owner(slot) {
                return Err(alloc::ERR_NOT_OWNER);
            }
            result
        }
        n if n < 0 => Err(n),
        _ => disk::disk_read(id),
    }
}

fn locked_load(fd: i32, id: &[u8; ID_LEN]) -> Result<Vec<u8>, i32> {
    let mut ram = ram::Ram::new(fd);
    if let Ok(Some(bytes)) = cache::load(&mut ram, id) {
        return Ok(bytes);
    }
    // Hold the same lease from lookup through publication; a stale
    // disk snapshot must never be inserted after a management mutation.
    let bytes = disk::disk_read(id)?;
    // The durable snapshot is authoritative even if advisory cache I/O fails.
    // The cache publishes only complete entries.
    let _ = cache::fill(&mut ram, id, &bytes);
    Ok(bytes)
}
