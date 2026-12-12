//! Query, listing and recoverable removal on `Disk`.
use super::{Disk, EINVAL, EIO, abi, count, is_missing, mut_ptr, ptr, status};

impl Disk {
    pub fn open_read(&self, path: &str) -> Result<Option<super::Reader>, i32> {
        super::Reader::open(path, self)
    }

    pub fn exists(&self, path: &str) -> Result<bool, i32> {
        let rc = unsafe { abi::exists(ptr(path.as_bytes()), path.len() as u64) };
        if rc < 0 { Err(rc) } else { Ok(rc != 0) }
    }

    pub fn list(&self, dir: &str) -> Result<Vec<String>, i32> {
        let raw = unsafe { abi::open_directory(ptr(dir.as_bytes()), dir.len() as u64) };
        if is_missing(raw) {
            return Ok(Vec::new());
        }
        let fd = self.check(raw)?;
        let mut names = Vec::new();
        let mut buf = [0u8; 256];
        let result = loop {
            let n = count(i64::from(unsafe {
                abi::next_entry(fd, mut_ptr(&mut buf), 256)
            }))?;
            if n == 0 {
                break Ok(names);
            }
            if n > buf.len() {
                break Err(EIO);
            }
            match String::from_utf8(buf[..n].to_vec()) {
                Ok(name) => names.push(name),
                Err(_) => break Err(EINVAL),
            }
        };
        let _ = unsafe { abi::close(fd) };
        result
    }

    pub fn remove_if_exists(&self, path: &str) -> Result<(), i32> {
        match status(unsafe { abi::delete(ptr(path.as_bytes()), path.len() as u64) }) {
            Ok(()) => super::tree::sync_parent_of(path),
            Err(e) if is_missing(e) => super::tree::sync_parent_of(path),
            Err(e) => Err(e),
        }
    }
}
