//! Open and size one private RAM view for a single CAS.
use super::{ERANGE, abi, status};

pub fn open_sized(target: u64) -> Result<i32, i32> {
    let fd = unsafe { abi::open_ram() };
    if fd < 0 {
        return Err(fd);
    }
    let at = unsafe { abi::seek(fd, target as i64) };
    if at == target as i64 {
        return Ok(fd);
    }
    let grown = if at == i64::from(ERANGE) {
        status(unsafe { abi::truncate(fd, target) })
    } else {
        Err(ERANGE)
    };
    match grown {
        Ok(()) => Ok(fd),
        Err(e) => {
            let _ = unsafe { abi::close(fd) };
            Err(e)
        }
    }
}
