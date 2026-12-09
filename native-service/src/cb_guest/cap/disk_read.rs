use super::{call, wire};
pub(super) const CHUNK_CAP: usize = 8192;
pub struct FileReader {
    fd: i32,
}
impl FileReader {
    pub fn open(path: &str) -> Result<Option<Self>, i32> {
        let mut req = vec![wire::OPEN_DISK];
        wire::put_bytes(&mut req, path.as_bytes());
        wire::put_u32(&mut req, 1);
        match wire::descriptor_reply(call::call(&req))? {
            fd if wire::is_missing(fd) => Ok(None),
            fd if fd < 0 => Err(fd),
            fd => Ok(Some(Self { fd })),
        }
    }
    pub fn read(&mut self, out: &mut [u8]) -> Result<usize, i32> {
        let cap = out.len().min(CHUNK_CAP);
        if cap == 0 {
            return Ok(0);
        }
        let mut r = vec![wire::READ];
        wire::put_u32(&mut r, self.fd as u32);
        wire::put_u32(&mut r, cap as u32);
        let (n, b) = call::call_with_capacity(&r, cap + 4)?;
        let size = wire::exact_payload(n, &b, cap)?;
        out[..size].copy_from_slice(&b[..size]);
        Ok(size)
    }
    pub fn close(&mut self) -> Result<(), i32> {
        let fd = std::mem::replace(&mut self.fd, -1);
        if fd < 0 { Ok(()) } else { close(fd) }
    }
}
pub fn close(fd: i32) -> Result<(), i32> {
    let mut r = vec![wire::CLOSE];
    wire::put_u32(&mut r, fd as u32);
    call::status_code(&r)
}
