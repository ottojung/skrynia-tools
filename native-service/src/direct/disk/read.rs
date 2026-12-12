//! Sequential reads of one private disk descriptor.
use super::{Disk, abi, count, is_missing, mut_ptr, ptr, status};

pub struct Reader {
    fd: i32,
}

impl Reader {
    pub(crate) fn open(path: &str, disk: &Disk) -> Result<Option<Self>, i32> {
        let fd = unsafe { abi::open_disk(ptr(path.as_bytes()), path.len() as u64, 1) };
        if is_missing(fd) {
            return Ok(None);
        }
        Ok(Some(Self {
            fd: disk.check(fd)?,
        }))
    }

    pub fn read(&mut self, out: &mut [u8]) -> Result<usize, i32> {
        if out.is_empty() {
            return Ok(0);
        }
        count(unsafe { abi::read(self.fd, mut_ptr(out), out.len() as u64) })
    }

    pub fn close(&mut self) -> Result<(), i32> {
        if self.fd < 0 {
            return Ok(());
        }
        status(unsafe { abi::close(std::mem::replace(&mut self.fd, -1)) })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        if self.fd >= 0 {
            let _ = unsafe { abi::close(self.fd) };
        }
    }
}
