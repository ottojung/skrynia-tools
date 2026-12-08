use super::{abi, alloc};
mod io;
/// Sequential view of the shared RAM object with an exact tracked position.
pub(super) struct Ram {
    pub(super) fd: i32,
    pub(super) pos: u64,
}

impl Ram {
    pub(super) fn new(fd: i32) -> Self {
        Self { fd, pos: 0 }
    }

    fn at(&mut self, offset: u64) -> Result<(), i32> {
        let delta = offset as i64 - self.pos as i64;
        let seen = unsafe { abi::seek(self.fd, delta) };
        if seen != offset as i64 {
            return Err(alloc::ERR_RANGE);
        }
        self.pos = offset;
        Ok(())
    }
}

impl Drop for Ram {
    fn drop(&mut self) {
        // The ABI stream position is relative; leave the shared object at 0.
        unsafe { abi::seek(self.fd, -(self.pos as i64)) };
    }
}
