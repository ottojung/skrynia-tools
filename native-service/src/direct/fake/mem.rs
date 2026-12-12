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

pub unsafe fn secure_random_bits(dst: u64, bits: u64) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        let n = bits as usize / 8;
        let out = unsafe { core::slice::from_raw_parts_mut(dst as usize as *mut u8, n) };
        for byte in out.iter_mut() {
            b.rand = b.rand.wrapping_add(1).max(1);
            *byte = b.rand;
        }
        0
    })
}
