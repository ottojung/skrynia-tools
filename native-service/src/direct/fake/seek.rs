//! Fake relative seek and RAM growth.
use super::{Fd, S};

pub unsafe fn seek(fd: i32, shift: i64) -> i64 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        let pos = match b.get_mut(fd) {
            Some(Fd::Ram { pos }) => pos,
            _ => return -2,
        };
        let next = (*pos as i64).checked_add(shift).unwrap_or(i64::MAX);
        if next < 0 {
            return -6;
        }
        *pos = next as usize;
        next
    })
}

pub unsafe fn truncate(fd: i32, size: u64) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        if !matches!(b.get(fd), Some(Fd::Ram { .. })) {
            return -2;
        }
        let n = size as usize;
        if n > 64 * 1024 * 1024 {
            return -6;
        }
        b.ram.resize(n, 0);
        0
    })
}
