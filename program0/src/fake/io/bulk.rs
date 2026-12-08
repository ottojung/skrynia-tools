use super::{Kind, S, read1, write1};

pub fn set_read_result(rc: i64) {
    S.with(|s| s.borrow_mut().read_result = Some(rc));
}
pub fn set_write_result(rc: i64) {
    S.with(|s| s.borrow_mut().write_result = Some(rc));
}

pub unsafe fn read(fd: i32, dst: u64, len: u64) -> i64 {
    if S.with(|s| {
        let b = s.borrow();
        b.ram_read_error && matches!(b.get(fd), Some(Kind::Ram))
    }) {
        return -7;
    }
    if let Some(rc) = S.with(|s| s.borrow().read_result) {
        return rc;
    }
    let mode = S.with(|s| match s.borrow().get(fd) {
        Some(Kind::Input | Kind::Ram | Kind::Disk(_)) => 0,
        Some(_) => -4,
        None => -2,
    });
    if mode != 0 {
        return mode;
    }
    let out = unsafe { core::slice::from_raw_parts_mut(dst as usize as *mut u8, len as usize) };
    for (i, byte) in out.iter_mut().enumerate() {
        match unsafe { read1(fd) } {
            -1 => return i as i64,
            e if e < 0 => return if i == 0 { i64::from(e) } else { i as i64 },
            b => *byte = b as u8,
        }
    }
    len as i64
}

pub unsafe fn write(fd: i32, src: u64, len: u64) -> i64 {
    if let Some(rc) = S.with(|s| s.borrow().write_result) {
        return rc;
    }
    let mode = S.with(|s| match s.borrow().get(fd) {
        Some(Kind::Output | Kind::Ram | Kind::Disk(_)) => 0,
        Some(_) => -4,
        None => -2,
    });
    if mode != 0 {
        return mode;
    }
    let n = S.with(|s| {
        let b = s.borrow();
        match (b.get(fd), b.ram_write_error_at) {
            (Some(Kind::Ram), Some(at)) => len.min(at.saturating_sub(b.fpos[fd as usize]) as u64),
            _ => len,
        }
    });
    if n == 0 && len != 0 {
        return -7;
    }
    let bytes = unsafe { core::slice::from_raw_parts(src as usize as *const u8, n as usize) };
    for (i, byte) in bytes.iter().enumerate() {
        let rc = unsafe { write1(fd, i32::from(*byte)) };
        if rc != 0 {
            return if i == 0 { i64::from(rc) } else { i as i64 };
        }
    }
    n as i64
}
