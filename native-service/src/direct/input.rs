//! Borrowed invocation input descriptor. The kernel owns its lifetime.
use super::{EIO, abi, count, mut_ptr};
use std::io::{self, Read};

/// Stream a transport descriptor without taking ownership or closing it.
pub struct InputReader {
    fd: i32,
}

impl InputReader {
    pub const fn new(fd: i32) -> Self {
        Self { fd }
    }
}

impl Read for InputReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        read_chunk(self.fd, out).map_err(|code| io::Error::other(format!("ABI read: {code}")))
    }
}

/// A bulk read never reports progress outside the caller's slice.
pub(super) fn read_chunk(fd: i32, out: &mut [u8]) -> Result<usize, i32> {
    if out.is_empty() {
        return Ok(0);
    }
    let n = count(unsafe { abi::read(fd, mut_ptr(out), out.len() as u64) })?;
    if n > out.len() { Err(EIO) } else { Ok(n) }
}
