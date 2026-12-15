#![allow(dead_code, unused_imports)]

mod fixture;
mod net;
mod spawn;

pub use fixture::Fixture;
pub use net::{client, wait_ready};
mod exchange;
pub use exchange::{args, code, post, prepare};

use std::path::PathBuf;

pub fn source(f: &Fixture, rel: &str, content: &[u8]) -> PathBuf {
    let path = f.disk.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("source parents");
    }
    std::fs::write(&path, content).expect("source file");
    path
}

pub fn published(f: &Fixture, rel: &str) -> Option<Vec<u8>> {
    let path = f.nginx.join(rel);
    if !std::fs::symlink_metadata(&path).ok()?.is_file() {
        return None;
    }
    std::fs::read(path).ok()
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
