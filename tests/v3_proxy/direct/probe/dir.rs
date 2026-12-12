//! Directory listing and closed-handle probes.
use super::{io, path, sys};

pub fn dir_entry(output: i32, name: &[u8]) {
    let fd = unsafe { sys::open_directory(path::ptr(name), name.len() as u64) };
    if fd < 0 {
        io::answer(output, fd, b"");
        return;
    }
    let mut entry = [0u8; 256];
    let n = unsafe { sys::next_entry(fd, entry.as_mut_ptr() as u64, entry.len() as u64) };
    unsafe { sys::close(fd) };
    if n <= 0 {
        io::answer(output, n, b"");
    } else {
        io::answer(output, 0, &entry[..n as usize]);
    }
}

/// Open, close, then prove the identity is dead for both read and close.
pub fn closed_handle(output: i32, name: &[u8]) {
    let fd = path::open(name, 1);
    if fd < 0 {
        io::answer(output, fd, b"");
        return;
    }
    unsafe { sys::close(fd) };
    let mut byte = [0u8; 1];
    let read = path::get(fd, &mut byte);
    let again = unsafe { sys::close(fd) };
    let mut body = [0u8; 8];
    body[..4].copy_from_slice(&(read as i32).to_le_bytes());
    body[4..].copy_from_slice(&again.to_le_bytes());
    io::answer(output, 0, &body);
}
