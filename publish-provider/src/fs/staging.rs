//! A pending hard link is outside the served tree and cleaned up on error.

use super::abi;
use std::ffi::{CStr, CString};
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicU64, Ordering};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(super) struct Pending<'a> {
    stage: &'a OwnedFd,
    name: CString,
}

impl<'a> Pending<'a> {
    pub(super) fn link(stage: &'a OwnedFd, source: &OwnedFd) -> Result<Self, u32> {
        // A procfs FD reference names the pinned inode. AT_EMPTY_PATH needs
        // an extra capability for linkat; following this trusted link does not.
        let source = CString::new(format!("/proc/self/fd/{}", source.as_raw_fd()))
            .map_err(|_| abi::INTERNAL)?;
        for _ in 0..100 {
            let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let name = CString::new(format!("pending-{}-{sequence}", std::process::id()))
                .map_err(|_| abi::INTERNAL)?;
            let rc = unsafe {
                libc::linkat(
                    libc::AT_FDCWD,
                    source.as_ptr(),
                    stage.as_raw_fd(),
                    name.as_ptr(),
                    libc::AT_SYMLINK_FOLLOW,
                )
            };
            if rc == 0 {
                return Ok(Self { stage, name });
            }
            if std::io::Error::last_os_error().raw_os_error() != Some(libc::EEXIST) {
                break;
            }
        }
        Err(abi::IO_ERROR)
    }

    pub(super) fn name(&self) -> &CStr {
        &self.name
    }
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        // renameat does nothing when the two names already refer to the
        // same inode, so even a successful replacement can leave this link.
        unsafe { libc::unlinkat(self.stage.as_raw_fd(), self.name.as_ptr(), 0) };
    }
}
