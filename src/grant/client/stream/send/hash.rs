//! Size and digest over the exact bytes sent.
use sha2::{Digest, Sha256};
use std::io::Read;
use std::sync::{Arc, Mutex};

pub struct Progress {
    count: u64,
    hasher: Sha256,
}

pub type Shared = Arc<Mutex<Progress>>;

pub struct Hashed<R> {
    inner: R,
    shared: Shared,
}

pub fn wrap<R>(inner: R) -> (Hashed<R>, Shared) {
    let shared = Arc::new(Mutex::new(Progress {
        count: 0,
        hasher: Sha256::new(),
    }));
    (
        Hashed {
            inner,
            shared: shared.clone(),
        },
        shared,
    )
}

impl<R: Read> Read for Hashed<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(out)?;
        if n > 0 {
            let mut progress = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            progress.count += n as u64;
            progress.hasher.update(&out[..n]);
        }
        Ok(n)
    }
}

pub fn finish(shared: &Shared) -> (u64, String) {
    let mut progress = shared.lock().unwrap_or_else(|e| e.into_inner());
    let count = progress.count;
    let digest = hex::encode(std::mem::replace(&mut progress.hasher, Sha256::new()).finalize());
    (count, digest)
}
