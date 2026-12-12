//! Do not replace directories, symlinks or special files in the public root.
//! Regular files are managed output under the exclusive-writer
//! operating contract.

use super::abi;
use std::ffi::CStr;
use std::os::fd::{AsRawFd, OwnedFd};

pub(super) fn managed_or_absent(dir: &OwnedFd, name: &CStr) -> Result<(), u32> {
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    let rc = unsafe {
        libc::fstatat(
            dir.as_raw_fd(),
            name.as_ptr(),
            &mut stat,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if rc != 0 {
        return match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::ENOENT) => Ok(()),
            _ => Err(abi::IO_ERROR),
        };
    }
    if stat.st_mode & libc::S_IFMT == libc::S_IFREG {
        Ok(())
    } else {
        Err(abi::DEST_CONFLICT)
    }
}
