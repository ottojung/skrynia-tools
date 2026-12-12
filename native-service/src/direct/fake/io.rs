//! Fake bulk descriptor I/O over caller memory.
use super::{Fd, S};

fn bytes(ptr: u64, len: u64) -> Vec<u8> {
    unsafe { core::slice::from_raw_parts(ptr as usize as *const u8, len as usize) }.to_vec()
}

pub unsafe fn open_disk(path: u64, len: u64, mode: i32) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        let name = String::from_utf8_lossy(&bytes(path, len)).into_owned();
        b.log.push(format!("open:{name}:{mode}"));
        if mode == 1 {
            if !b.files.contains_key(&name) {
                return -8;
            }
            return b.fd(Fd::File {
                path: name,
                pos: 0,
                write: false,
            });
        }
        if mode == 15 {
            b.files.insert(name.clone(), Vec::new());
            return b.fd(Fd::File {
                path: name,
                pos: 0,
                write: true,
            });
        }
        -3
    })
}

pub unsafe fn close(fd: i32) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        if b.get(fd).is_none() {
            return -2;
        }
        b.fds[fd as usize] = Fd::Closed;
        0
    })
}
