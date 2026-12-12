use super::abi;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

pub(super) fn dup(root: &OwnedFd) -> Result<OwnedFd, u32> {
    let raw = unsafe { libc::fcntl(root.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 0) };
    if raw < 0 {
        Err(abi::IO_ERROR)
    } else {
        Ok(unsafe { OwnedFd::from_raw_fd(raw) })
    }
}

pub(super) fn sync_dir(dir: &OwnedFd) -> Result<(), u32> {
    sync_dir_raw(dir.as_raw_fd())
}

pub(super) fn sync_dir_raw(dir: i32) -> Result<(), u32> {
    if unsafe { libc::fsync(dir) } == 0 {
        Ok(())
    } else {
        Err(abi::IO_ERROR)
    }
}
