//! Monotone metadata initialization and per-request owner tags.
use super::{BUSY, ERR_RANGE, FREE, META_AT, SLOTS, abi};

/// Query the actual cursor and return the descriptor to offset zero.
fn rewind(fd: i32) -> Result<(), i32> {
    let pos = unsafe { abi::seek(fd, 0) };
    if pos < 0 {
        return Err(ERR_RANGE);
    }
    if pos == 0 || unsafe { abi::seek(fd, -pos) } == 0 {
        Ok(())
    } else {
        Err(ERR_RANGE)
    }
}

/// Grow the shared RAM object to at least `target` bytes, never shrinking it.
/// Returns with the stream position restored to zero on success.
///
/// The kernel compares and grows the object in one operation. Rewinding
/// serves subsequent stream I/O; cursor movements do not detect capacity.
pub fn ensure_to(fd: i32, target: u64) -> Result<(), i32> {
    let target = i64::try_from(target).map_err(|_| ERR_RANGE)?;
    rewind(fd)?;
    if unsafe { abi::truncate(fd, target, -1) } != 0 {
        return Err(ERR_RANGE);
    }
    Ok(())
}

pub fn acquire(fd: i32) -> Result<u64, i32> {
    for i in 0..SLOTS {
        if super::cas(fd, META_AT + i, FREE, BUSY) == FREE {
            return Ok(i);
        }
    }
    Err(ERR_RANGE)
}

pub fn release(fd: i32, index: u64) {
    super::cas(fd, META_AT + index, BUSY, FREE);
}
