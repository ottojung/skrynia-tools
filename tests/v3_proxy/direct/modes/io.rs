//! Transport descriptor helpers shared by the direct-ABI probes.
//! The kernel passes both handles to `skrynia_main`; there is no framing.

#[link(wasm_import_module = "skrynia_v3_3")]
unsafe extern "C" {
    fn read(fd: i32, dst: u64, len: u64) -> i64;
    fn write(fd: i32, src: u64, len: u64) -> i64;
}

pub fn count(raw: i64) -> Result<usize, i32> {
    if raw < 0 { Err(raw as i32) } else { Ok(raw as usize) }
}

/// Read until EOF or the buffer is full; returns the number of bytes.
pub fn receive(fd: i32, buf: &mut [u8]) -> Result<usize, i32> {
    let mut len = 0;
    while len < buf.len() {
        let n = count(unsafe {
            read(fd, buf[len..].as_mut_ptr() as u64, (buf.len() - len) as u64)
        })?;
        if n == 0 {
            break;
        }
        len += n;
    }
    Ok(len)
}

/// Write every byte; a zero-length write is a hard failure.
pub fn send(fd: i32, bytes: &[u8]) -> Result<(), i32> {
    let mut done = 0;
    while done < bytes.len() {
        let n = count(unsafe {
            write(fd, bytes[done..].as_ptr() as u64, (bytes.len() - done) as u64)
        })?;
        if n == 0 {
            return Err(-5);
        }
        done += n;
    }
    Ok(())
}

/// Reply `[i32 code][body]`; a transport failure ends the probe silently.
pub fn answer(fd: i32, code: i32, body: &[u8]) {
    let head = code.to_le_bytes();
    if send(fd, &head).is_err() {
        return;
    }
    let _ = send(fd, body);
}
