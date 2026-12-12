//! Two bind mounts from one device do not share a link/rename domain.

use std::os::fd::{AsRawFd, OwnedFd};

pub(super) fn common([source, public, stage]: [&OwnedFd; 3]) -> Result<(), String> {
    let id = mount_id(source)?;
    if mount_id(public)? == id && mount_id(stage)? == id {
        Ok(())
    } else {
        Err("source, nginx and publication stage roots must share one mount".into())
    }
}

fn mount_id(fd: &OwnedFd) -> Result<u64, String> {
    let mut metadata: libc::statx = unsafe { std::mem::zeroed() };
    let rc = unsafe {
        libc::statx(
            fd.as_raw_fd(),
            c"".as_ptr(),
            libc::AT_EMPTY_PATH,
            libc::STATX_MNT_ID,
            &mut metadata,
        )
    };
    if rc != 0 || metadata.stx_mask & libc::STATX_MNT_ID == 0 {
        return Err("cannot determine publication mount (Linux statx mount ID required)".into());
    }
    Ok(metadata.stx_mnt_id)
}
