use super::{call, wire};
const CHUNK_CAP: usize = 8192;

/// Bounded sequential reader over one private disk descriptor.
pub struct FileReader {
    fd: i32,
}
impl FileReader {
    pub fn open(path: &str) -> Result<Option<Self>, i32> {
        let mut req = vec![wire::OPEN_DISK];
        wire::put_bytes(&mut req, path.as_bytes());
        wire::put_u32(&mut req, 1);
        let fd = wire::descriptor_reply(call::call(&req))?;
        if wire::is_missing(fd) {
            return Ok(None);
        }
        if fd < 0 {
            return Err(fd);
        }
        Ok(Some(Self { fd }))
    }
    pub fn read(&mut self, out: &mut [u8]) -> Result<usize, i32> {
        if out.is_empty() {
            return Ok(0);
        }
        let cap = out.len().min(CHUNK_CAP);
        let mut r = vec![wire::READ];
        wire::put_u32(&mut r, self.fd as u32);
        wire::put_u32(&mut r, cap as u32);
        let (n, b) = call::call_with_capacity(&r, cap + 4)?;
        let size = wire::exact_payload(n, &b, cap)?;
        out[..size].copy_from_slice(&b[..size]);
        Ok(size)
    }
    pub fn close(&mut self) -> Result<(), i32> {
        if self.fd < 0 {
            return Ok(());
        }
        let fd = self.fd;
        self.fd = -1;
        close(fd)
    }
}

pub fn read_all(path: &str) -> Result<Option<Vec<u8>>, i32> {
    let Some(mut file) = FileReader::open(path)? else {
        return Ok(None);
    };
    let mut out = Vec::new();
    let mut buf = [0u8; CHUNK_CAP];
    loop {
        let size = match file.read(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                let _ = file.close();
                return Err(e);
            }
        };
        if size == 0 {
            let _ = file.close();
            return Ok(Some(out));
        }
        out.extend_from_slice(&buf[..size]);
    }
}
pub fn close(fd: i32) -> Result<(), i32> {
    let mut r = vec![wire::CLOSE];
    wire::put_u32(&mut r, fd as u32);
    call::status_code(&r)
}
