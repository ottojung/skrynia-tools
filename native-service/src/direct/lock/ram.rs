//! Open and size one private RAM view for a single CAS.
use super::{ERANGE, abi, status};

pub fn open_with_byte(byte: u64) -> Result<i32, i32> {
    let min = i64::try_from(byte)
        .ok()
        .and_then(|offset| offset.checked_add(1))
        .ok_or(ERANGE)?;
    let fd = unsafe { abi::open_ram() };
    if fd < 0 {
        return Err(fd);
    }
    match status(unsafe { abi::truncate(fd, min, -1) }) {
        Ok(()) => Ok(fd),
        Err(e) => {
            let _ = unsafe { abi::close(fd) };
            Err(e)
        }
    }
}
