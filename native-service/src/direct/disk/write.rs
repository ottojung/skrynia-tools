//! Bounded staged files published by same-directory rename.
use super::{Disk, abi, ptr, status, write_all};

pub struct Staged {
    fd: i32,
}

impl Staged {
    pub(crate) fn create(path: &str, disk: &Disk) -> Result<Self, i32> {
        if let Some((dir, _)) = path.rsplit_once('/') {
            super::tree::mkdir_p(dir)?;
        }
        let fd = unsafe { abi::open_disk(ptr(path.as_bytes()), path.len() as u64, 15) };
        Ok(Self {
            fd: disk.check(fd)?,
        })
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<(), i32> {
        write_all(self.fd, bytes)
    }

    pub fn sync(&mut self) -> Result<(), i32> {
        status(unsafe { abi::sync(self.fd) })
    }

    pub fn close(&mut self) -> Result<(), i32> {
        if self.fd < 0 {
            return Ok(());
        }
        status(unsafe { abi::close(std::mem::replace(&mut self.fd, -1)) })
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if self.fd >= 0 {
            let _ = unsafe { abi::close(self.fd) };
        }
    }
}
