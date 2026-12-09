//! Monotone metadata initialization and per-request owner tags.
use super::{BUSY, ERR_RANGE, FREE, META_AT, SLOTS, abi};

#[cfg(test)]
pub fn ensure(fd: i32) -> Result<(), i32> {
    ensure_to(fd, super::META_END)
}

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
/// `seek` is relative, so the cursor is queried and rewound before probing.
/// Truncation follows only an exact range error from a zero-based probe,
/// which proves the object is shorter than `target` (`-6` ERANGE per the
/// kernel seek contract). Any other probe error fails closed without a
/// resize, since it proves nothing about the object size.
pub fn ensure_to(fd: i32, target: u64) -> Result<(), i32> {
    let target = i64::try_from(target).map_err(|_| ERR_RANGE)?;
    rewind(fd)?;
    let at = unsafe { abi::seek(fd, target) };
    if at == target {
        return rewind(fd);
    }
    if at != i64::from(ERR_RANGE) {
        let _ = rewind(fd);
        return Err(ERR_RANGE);
    }
    rewind(fd)?;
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
