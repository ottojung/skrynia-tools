//! Bulk transport-fd pumps: whole-buffer reads and writes.
use super::{abi, count, input::read_chunk, ptr};

/// Read until EOF (`0`) or `limit` bytes. Short counts are progress.
pub fn read_all(fd: i32, limit: usize) -> Result<Vec<u8>, i32> {
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let cap = (limit - out.len()).min(buf.len());
        if cap == 0 {
            return Ok(out);
        }
        match read_chunk(fd, &mut buf[..cap])? {
            0 => return Ok(out),
            n => out.extend_from_slice(&buf[..n]),
        }
    }
}

/// Write every byte; a short count is progress, `0` is a failure.
pub fn write_all(fd: i32, bytes: &[u8]) -> Result<(), i32> {
    let mut done = 0usize;
    while done < bytes.len() {
        match count(unsafe { abi::write(fd, ptr(&bytes[done..]), (bytes.len() - done) as u64) })? {
            0 => return Err(super::EIO),
            n if n <= bytes.len() - done => done += n,
            _ => return Err(super::EIO),
        }
    }
    Ok(())
}
