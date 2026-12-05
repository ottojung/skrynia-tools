use super::{call, wire};
const CHUNK_CAP: usize = 8192;
pub fn read_all(path: &str) -> Result<Option<Vec<u8>>, i32> {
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
    let mut out = Vec::new();
    loop {
        let mut r = vec![wire::READ];
        wire::put_u32(&mut r, fd as u32);
        wire::put_u32(&mut r, CHUNK_CAP as u32);
        let read = call::call_with_capacity(&r, CHUNK_CAP + 4);
        let (n, b) = match read {
            Ok(v) => v,
            Err(e) => {
                let _ = close(fd);
                return Err(e);
            }
        };
        if n < 0 {
            let _ = close(fd);
            return Err(n);
        }
        let size = match wire::exact_payload(n, &b, CHUNK_CAP) {
            Ok(size) => size,
            Err(e) => {
                let _ = close(fd);
                return Err(e);
            }
        };
        if size == 0 {
            let _ = close(fd);
            return Ok(Some(out));
        }
        out.extend_from_slice(&b);
    }
}
pub fn close(fd: i32) -> Result<(), i32> {
    let mut r = vec![wire::CLOSE];
    wire::put_u32(&mut r, fd as u32);
    call::status_code(&r)
}
