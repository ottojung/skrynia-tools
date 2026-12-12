use super::{abi, alloc};
mod io;
mod memory;
/// Always query the descriptor cursor: a failed or partial transfer may
/// have advanced it, and seek failures cannot justify a guessed position.
pub(super) struct Ram {
    pub(super) fd: i32,
}

impl Ram {
    pub(super) fn new(fd: i32) -> Self {
        Self { fd }
    }

    fn at(&mut self, offset: u64) -> Result<(), i32> {
        let pos = unsafe { abi::seek(self.fd, 0) };
        if pos < 0 {
            return Err(i32::try_from(pos).unwrap_or(-3));
        }
        let offset = i64::try_from(offset).map_err(|_| alloc::ERR_RANGE)?;
        if unsafe { abi::seek(self.fd, offset - pos) } != offset {
            return Err(alloc::ERR_RANGE);
        }
        Ok(())
    }
}

impl Drop for Ram {
    fn drop(&mut self) {
        let pos = unsafe { abi::seek(self.fd, 0) };
        if pos > 0 {
            unsafe { abi::seek(self.fd, -pos) };
        }
    }
}
