//! The only public file mutations: replace using one rename, or unlink.

use super::{abi, staging};
use std::ffi::CStr;
use std::os::fd::{AsRawFd, OwnedFd};

pub(super) fn replace(
    stage: &OwnedFd,
    dir: &OwnedFd,
    name: &CStr,
    source: OwnedFd,
) -> Result<(), u32> {
    let pending = staging::Pending::link(stage, &source)?;
    let rc = unsafe {
        libc::renameat(
            stage.as_raw_fd(),
            pending.name().as_ptr(),
            dir.as_raw_fd(),
            name.as_ptr(),
        )
    };
    if rc == 0 { Ok(()) } else { Err(abi::IO_ERROR) }
}

pub(super) fn remove(dir: &OwnedFd, name: &CStr) -> Result<(), u32> {
    let rc = unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), 0) };
    if rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::ENOENT) {
        Ok(())
    } else {
        Err(abi::IO_ERROR)
    }
}
