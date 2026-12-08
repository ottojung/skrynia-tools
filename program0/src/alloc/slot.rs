//! Monotone metadata initialization and per-request owner tags.
use super::{BUSY, ERR_RANGE, FREE, META_AT, SLOTS, abi};

#[cfg(test)]
pub fn ensure(fd: i32) -> Result<(), i32> {
    ensure_to(fd, super::META_END)
}

/// Grow the shared RAM object to at least `target` bytes, never shrinking it.
/// Returns with the stream position restored to zero on success.
pub fn ensure_to(fd: i32, target: u64) -> Result<(), i32> {
    let target = target as i64;
    let at = unsafe { abi::seek(fd, target) };
    if at == target {
        return if unsafe { abi::seek(fd, -target) } == 0 {
            Ok(())
        } else {
            Err(ERR_RANGE)
        };
    }
    if at > 0 && unsafe { abi::seek(fd, -at) } != 0 {
        return Err(ERR_RANGE);
    }
    if unsafe { abi::truncate(fd, target as u64) } != 0 {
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
