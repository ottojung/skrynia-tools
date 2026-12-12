//! Four disjoint, operator-owned roots opened once as confined directory
//! descriptors. The source root is never served; only explicit hard links are published.

mod check;
mod mounts;

use std::ffi::CString;
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub struct Roots {
    pub requests: OwnedFd,
    pub disk: OwnedFd,
    pub nginx: OwnedFd,
    pub staging: OwnedFd,
}

pub fn open(requests: &Path, disk: &Path, nginx: &Path, staging: &Path) -> Result<Roots, String> {
    let (requests, req_abs) = open_dir(requests)?;
    let (disk, disk_abs) = open_dir(disk)?;
    let (nginx, nginx_abs) = open_dir(nginx)?;
    let (staging, stage_abs) = open_dir(staging)?;
    check::roots([
        (&requests, &req_abs),
        (&disk, &disk_abs),
        (&nginx, &nginx_abs),
        (&staging, &stage_abs),
    ])?;
    mounts::common([&disk, &nginx, &staging])?;
    Ok(Roots {
        requests,
        disk,
        nginx,
        staging,
    })
}

fn open_dir(path: &Path) -> Result<(OwnedFd, PathBuf), String> {
    let abs = std::fs::canonicalize(path)
        .map_err(|e| format!("cannot resolve {}: {e}", path.display()))?;
    let name = CString::new(abs.as_os_str().as_bytes()).map_err(|_| "invalid root path")?;
    let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    let raw = unsafe { libc::open(name.as_ptr(), flags) };
    if raw < 0 {
        return Err(format!(
            "cannot open {}: {}",
            abs.display(),
            std::io::Error::last_os_error()
        ));
    }
    Ok((unsafe { OwnedFd::from_raw_fd(raw) }, abs))
}
