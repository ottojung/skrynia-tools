use super::{ID_LEN, abi, code, path};
use skrynia_program_repository::PATH_LEN;
pub(super) fn disk_read(id: &[u8; ID_LEN]) -> Result<Vec<u8>, i32> {
    let path = path(id);
    let src = unsafe { abi::open_disk(path.as_ptr() as u64, PATH_LEN as u64, 1) };
    if src < 0 {
        return Err(src);
    }
    let result = read_code(src);
    unsafe { abi::close(src) };
    result
}

fn read_code(src: i32) -> Result<Vec<u8>, i32> {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let cap = (code::MAX_CODE - bytes.len()).min(chunk.len());
        if cap == 0 {
            return match unsafe { abi::read1(src) } {
                -1 => Ok(bytes),
                b if b < 0 => Err(b),
                _ => Err(-6),
            };
        }
        let n = unsafe { abi::read(src, chunk.as_mut_ptr() as u64, cap as u64) };
        if n < 0 {
            return Err(i32::try_from(n).unwrap_or(-3));
        }
        if n == 0 {
            return Ok(bytes);
        }
        let part = chunk
            .get(..cap)
            .and_then(|b| b.get(..n as usize))
            .ok_or(-5)?;
        bytes.try_reserve(part.len()).map_err(|_| -5)?;
        bytes.extend_from_slice(part);
    }
}
