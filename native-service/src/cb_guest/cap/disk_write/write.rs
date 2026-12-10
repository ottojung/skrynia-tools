use super::{call, wire};

/// Open a write-only descriptor for a private file below the user root.
#[cfg(target_arch = "wasm32")]
pub fn open_write(path: &str) -> Result<i32, i32> {
    let mut r = vec![wire::OPEN_DISK];
    wire::put_bytes(&mut r, path.as_bytes());
    // 15 is the historical create/truncate/write mode used by staging.
    wire::put_u32(&mut r, 15);
    wire::descriptor_reply(call::call(&r))
}

/// Write every offered byte, without forcing a sync after each chunk.
pub fn write_raw(fd: i32, bytes: &[u8]) -> Result<(), i32> {
    for ch in bytes.chunks(8192) {
        let mut done = 0;
        while done < ch.len() {
            let mut r = vec![wire::WRITE];
            wire::put_u32(&mut r, fd as u32);
            wire::put_bytes(&mut r, &ch[done..]);
            let n = wire::scalar_reply(call::call(&r))?;
            if n <= 0 {
                return Err(if n == 0 { -5 } else { n });
            }
            // A reply may acknowledge only the bytes offered in this request;
            // a larger count would end the loop early and report an incomplete
            // durable write as complete.
            if n as usize > ch.len() - done {
                return Err(-1);
            }
            done += n as usize;
        }
    }
    Ok(())
}

pub fn sync(fd: i32) -> Result<(), i32> {
    let mut s = vec![wire::SYNC];
    wire::put_u32(&mut s, fd as u32);
    call::status_code(&s)
}

pub fn write_bytes(fd: i32, bytes: &[u8]) -> Result<(), i32> {
    write_raw(fd, bytes)?;
    sync(fd)
}
