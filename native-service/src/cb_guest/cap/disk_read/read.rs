//! One bounded chunk read and descriptor close.
use super::{CHUNK_CAP, FileReader, call, wire};

impl FileReader {
    pub fn read(&mut self, out: &mut [u8]) -> Result<usize, i32> {
        let cap = out.len().min(CHUNK_CAP);
        if cap == 0 {
            return Ok(0);
        }
        let mut r = vec![wire::READ];
        wire::put_u32(&mut r, self.fd() as u32);
        wire::put_u32(&mut r, cap as u32);
        let (n, b) = call::call_with_capacity(&r, cap + 4)?;
        let size = wire::exact_payload(n, &b, cap)?;
        out[..size].copy_from_slice(&b[..size]);
        Ok(size)
    }
    pub fn close(&mut self) -> Result<(), i32> {
        let fd = self.take();
        if fd < 0 { Ok(()) } else { close(fd) }
    }
}

pub fn close(fd: i32) -> Result<(), i32> {
    let mut r = vec![wire::CLOSE];
    wire::put_u32(&mut r, fd as u32);
    call::status_code(&r)
}
