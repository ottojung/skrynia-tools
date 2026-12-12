//! Fake shared RAM, byte CAS, entropy and cursor movement.
use super::{Fd, S};

pub unsafe fn open_ram() -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        b.log.push("open_ram".to_owned());
        b.fd(Fd::Ram { pos: 0 })
    })
}

pub unsafe fn cas1(fd: i32, offset: u64, expected: i32, desired: i32) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        if !matches!(b.get(fd), Some(Fd::Ram { .. })) {
            return -2;
        }
        let at = offset as usize;
        if b.ram.len() <= at {
            b.ram.resize(at + 1, 0);
        }
        b.log.push(format!("cas:{at}:{expected}>{desired}"));
        let seen = b.ram[at] as i32;
        if seen == expected {
            b.ram[at] = desired as u8;
        }
        seen
    })
}

pub(super) fn write_ram(b: &mut super::State, fd: i32, chunk: &[u8]) -> i64 {
    let Some(Fd::Ram { pos }) = b.get(fd) else {
        return -2;
    };
    let start = *pos;
    let n = chunk.len().min(b.ram.len().saturating_sub(start));
    if n == 0 {
        return -7;
    }
    b.ram[start..start + n].copy_from_slice(&chunk[..n]);
    if let Some(Fd::Ram { pos }) = b.get_mut(fd) {
        *pos += n;
    }
    n as i64
}
