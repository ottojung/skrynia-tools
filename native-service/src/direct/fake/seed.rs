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
