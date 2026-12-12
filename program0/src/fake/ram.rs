//! RAM fakes: deterministic random bytes and single-byte CAS.
use super::{Kind, S};

pub unsafe fn cas1(fd: i32, offset: u64, expected: i32, desired: i32) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        if !matches!(b.get(fd), Some(Kind::Ram)) {
            return -2;
        }
        let (Ok(e), Ok(d), Some(cell)) = (
            u8::try_from(expected),
            u8::try_from(desired),
            b.ram.get_mut(offset as usize),
        ) else {
            return -3;
        };
        let seen = *cell;
        if seen == e {
            *cell = d;
        }
        i32::from(seen)
    })
}

pub unsafe fn truncate(fd: i32, min: i64, max: i64) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        if !matches!(b.get(fd), Some(Kind::Ram)) {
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
