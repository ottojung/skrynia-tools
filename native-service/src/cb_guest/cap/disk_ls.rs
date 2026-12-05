use super::disk_read::close;
use super::{call, wire};
const NAME_CAP: usize = 256;
pub fn list(dir: &str) -> Result<Vec<String>, i32> {
    let mut req = vec![wire::OPEN_DIR];
    wire::put_bytes(&mut req, dir.as_bytes());
    let fd = wire::descriptor_reply(call::call(&req))?;
    if wire::is_missing(fd) {
        return Ok(Vec::new());
    }
    if fd < 0 {
        return Err(fd);
    }
    let mut names = Vec::new();
    loop {
        let mut r = vec![wire::NEXT_ENTRY];
        wire::put_u32(&mut r, fd as u32);
        wire::put_u32(&mut r, NAME_CAP as u32);
        let (n, b) = match call::call_with_capacity(&r, NAME_CAP + 4) {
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
        let size = match wire::exact_payload(n, &b, NAME_CAP) {
            Ok(size) => size,
            Err(e) => {
                let _ = close(fd);
                return Err(e);
            }
        };
        if size == 0 {
            let _ = close(fd);
            return Ok(names);
        }
        let name = match String::from_utf8(b) {
            Ok(s) => s,
            Err(_) => {
                let _ = close(fd);
                return Err(-1);
            }
        };
        names.push(name);
    }
}
