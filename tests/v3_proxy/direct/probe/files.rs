//! File-shaped probe operations; each answers the output descriptor itself.
use super::{io, path, sys};

const READ: u32 = 1;
const WRITE: u32 = 2 | 4 | 16;

pub fn read_file(output: i32, name: &[u8]) {
    let fd = path::open(name, READ);
    if fd < 0 {
        io::answer(output, fd, b"");
        return;
    }
    let mut body = [0u8; 4096];
    let raw = path::get(fd, &mut body);
    unsafe { sys::close(fd) };
    match io::count(raw) {
        Ok(n) => io::answer(output, 0, &body[..n]),
        Err(e) => io::answer(output, e, b""),
    }
}

pub fn write_file(output: i32, rest: &[u8]) {
    let code = match path::word(rest, 0) {
        Some(len) => {
            let end = 4 + len as usize;
            match rest.get(4..end).zip(rest.get(end..)) {
                Some((name, data)) => write_open(name, data),
                None => -3,
            }
        }
        None => -3,
    };
    io::answer(output, code, b"");
}

fn write_open(name: &[u8], data: &[u8]) -> i32 {
    let fd = path::open(name, WRITE);
    if fd < 0 {
        return fd;
    }
    match path::put(fd, data) {
        n if n < 0 => n as i32,
        0 => 0,
        _ => unsafe { sys::close(fd) },
    }
}
