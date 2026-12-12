//! The private mailbox/source/staging and nginx roots must not overlap.

use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;

pub(super) fn roots(roots: [(&OwnedFd, &Path); 4]) -> Result<(), String> {
    for (i, (fd, path)) in roots.iter().enumerate() {
        let node = stat(fd)?;
        for (other_fd, other) in &roots[..i] {
            let other_node = stat(other_fd)?;
            if node.st_dev == other_node.st_dev && node.st_ino == other_node.st_ino {
                return Err("roots must be distinct directories".into());
            }
            if path.starts_with(other) || other.starts_with(path) {
                return Err(format!(
                    "roots must not overlap: {} vs {}",
                    path.display(),
                    other.display()
                ));
            }
        }
    }
    Ok(())
}

fn stat(fd: &OwnedFd) -> Result<libc::stat, String> {
    let mut metadata: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd.as_raw_fd(), &mut metadata) } != 0 {
        return Err(format!(
            "cannot inspect root: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(metadata)
}
