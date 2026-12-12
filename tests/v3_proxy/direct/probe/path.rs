//! Byte-slice helpers: pointer conversion, length prefixes and short writes.
use super::sys;

pub fn ptr(bytes: &[u8]) -> u64 {
    bytes.as_ptr() as u64
}

pub fn word(buf: &[u8], at: usize) -> Option<u32> {
    let bytes: [u8; 4] = buf.get(at..at + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

pub fn open(path: &[u8], mode: u32) -> i32 {
    unsafe { sys::open_disk(ptr(path), path.len() as u64, mode) }
}

pub fn put(fd: i32, body: &[u8]) -> i64 {
    let mut done = 0;
    while done < body.len() {
        let n = unsafe { sys::write(fd, ptr(&body[done..]), (body.len() - done) as u64) };
        if n <= 0 {
            return n;
        }
        done += n as usize;
    }
    done as i64
}

pub fn get(fd: i32, body: &mut [u8]) -> i64 {
    unsafe { sys::read(fd, body.as_mut_ptr() as u64, body.len() as u64) }
}
