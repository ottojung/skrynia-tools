//! Atomic replacement from a private staging directory.
use super::{Disk, EINVAL, abi, hex, ptr, random, status, write_all};

/// Publish a fully synced staged file. A rejected rename leaves the source
/// untouched: a journal-owned file must survive every failed publication.
pub fn publish_staged(staged: &str, path: &str) -> Result<(), i32> {
    let (dir, _) = path.rsplit_once('/').ok_or(EINVAL)?;
    super::tree::mkdir_p(dir)?;
    status(unsafe {
        abi::rename(
            ptr(staged.as_bytes()),
            staged.len() as u64,
            ptr(path.as_bytes()),
            path.len() as u64,
        )
    })?;
    super::tree::sync_dir(dir)?;
    let (source, _) = staged.rsplit_once('/').ok_or(EINVAL)?;
    if source != dir {
        super::tree::sync_dir(source)?;
    }
    Ok(())
}

impl Disk {
    pub fn write_atomic_staged(&self, path: &str, staging: &str, data: &[u8]) -> Result<(), i32> {
        let (dir, _) = path.rsplit_once('/').ok_or(EINVAL)?;
        super::tree::mkdir_p(dir)?;
        if staging != dir {
            super::tree::mkdir_p(staging)?;
        }
        let mut rnd = [0u8; 16];
        random::fill(&mut rnd)?;
        let tmp = format!("{staging}/.{}.tmp", hex(&rnd));
        let fd =
            self.check(unsafe { abi::open_disk(ptr(tmp.as_bytes()), tmp.len() as u64, 15) })?;
        let mut res = write_all(fd, data).and(status(unsafe { abi::sync(fd) }));
        res = res.and(status(unsafe { abi::close(fd) }));
        if let Err(e) = res {
            let _ = status(unsafe { abi::delete(ptr(tmp.as_bytes()), tmp.len() as u64) });
            return Err(e);
        }
        publish_staged(&tmp, path).inspect_err(|_| {
            let _ = status(unsafe { abi::delete(ptr(tmp.as_bytes()), tmp.len() as u64) });
        })
    }
}
