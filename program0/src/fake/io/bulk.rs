use super::{Kind, S, read1};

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
