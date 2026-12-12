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

pub unsafe fn truncate(fd: i32, min: i64, max: i64) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        if !matches!(b.get(fd), Some(Fd::Ram { .. })) {
            return -2;
        }
        if min < -1 || max < -1 || (max >= 0 && min > max) {
            return -3;
        }
        let current = b.ram.len() as i64;
        let max = if max < 0 { i64::MAX } else { max };
        let n = usize::try_from(current.max(min).min(max)).unwrap_or(usize::MAX);
        if n > 64 * 1024 * 1024 {
            return -6;
        }
        b.ram.resize(n, 0);
        0
    })
}
