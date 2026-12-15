use std::ffi::CString;
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
pub(super) fn open_dir(path: &Path) -> Result<(OwnedFd, PathBuf), String> {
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
