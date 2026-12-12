//! Install a fresh fake machine with input and files.
use super::state::{Fd, S, State};

pub fn seed(input: Vec<u8>, files: Vec<(String, Vec<u8>)>) {
    S.with(|s| {
        let mut b = s.borrow_mut();
        *b = State::default();
        b.input = input;
        for (path, bytes) in files {
            if let Some((dir, _)) = path.rsplit_once('/') {
                b.dirs.insert(dir.to_owned());
            }
            b.files.insert(path, bytes);
        }
        b.fd(Fd::Input { pos: 0 });
        b.fd(Fd::Output);
    });
}

pub unsafe fn secure_random_bits(dst: u64, bits: u64) -> i32 {
    S.with(|s| {
        let mut b = s.borrow_mut();
        let n = bits as usize / 8;
        let out = unsafe { core::slice::from_raw_parts_mut(dst as usize as *mut u8, n) };
        for byte in out.iter_mut() {
            b.rand = b.rand.wrapping_add(1).max(1);
            *byte = b.rand;
        }
        0
    })
}
