//! A native composition can authorize and publish under one publication lock.
//! The caller's authorization closure must not recursively acquire this lock.
use super::{Outcome, State, abi, apply, path, source};
use std::sync::MutexGuard;

pub struct Locked<'a> {
    state: &'a State,
    _guard: MutexGuard<'a, ()>,
}

impl State {
    pub fn acquire(&self) -> Result<Locked<'_>, super::Unknown> {
        Ok(Locked {
            state: self,
            _guard: self.lock.lock().map_err(|_| super::Unknown)?,
        })
    }
}

impl Locked<'_> {
    /// Source and destination are distinct relative paths under their
    /// respective pre-opened roots. Never copy object contents.
    pub fn publish(&self, source_path: &[u8], destination: &[u8]) -> Outcome {
        let Ok(src) = path::clean(source_path) else {
            return Ok(abi::INVALID_PATH);
        };
        let Ok(dst) = path::clean(destination) else {
            return Ok(abi::INVALID_PATH);
        };
        let roots = &self.state.roots;
        match source::open(roots, &src) {
            Ok(fd) => apply::publish_to(&roots.nginx, &roots.staging, &dst, fd),
            Err(code) => Ok(code),
        }
    }

    pub fn unpublish(&self, destination: &[u8]) -> Outcome {
        match path::clean(destination) {
            Ok(dst) => apply::unpublish_from(&self.state.roots.nginx, &dst),
            Err(_) => Ok(abi::INVALID_PATH),
        }
    }
}
