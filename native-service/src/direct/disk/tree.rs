//! Namespace creation, durable sync and parent helpers.
use super::{EINVAL, abi, ptr, status};

pub fn sync_fd(fd: i32) -> Result<(), i32> {
    let synced = status(unsafe { abi::sync(fd) });
    let closed = status(unsafe { abi::close(fd) });
    synced.and(closed)
}

pub fn sync_dir(dir: &str) -> Result<(), i32> {
    let fd = unsafe { abi::open_directory(ptr(dir.as_bytes()), dir.len() as u64) };
    if fd < 0 {
        return Err(fd);
    }
    sync_fd(fd)
}

pub fn sync_parent_of(path: &str) -> Result<(), i32> {
    let (dir, _) = path.rsplit_once('/').ok_or(EINVAL)?;
    sync_dir(dir)
}

pub fn mkdir_p(dir: &str) -> Result<(), i32> {
    let mut cur = String::new();
    let mut root = true;
    for part in dir.trim_end_matches('/').split('/') {
        if part.is_empty() {
            continue;
        }
        let parent = cur.clone();
        if !cur.is_empty() {
            cur.push('/');
        }
        cur.push_str(part);
        if root && (cur == "user" || cur == "operator") {
            root = false;
            continue;
        }
        root = false;
        status(unsafe { abi::mkdir(ptr(cur.as_bytes()), cur.len() as u64, 4) })?;
        if parent == "user" || parent == "operator" {
            sync_dir(&format!("{parent}/."))?;
        } else {
            sync_dir(&parent)?;
        }
    }
    Ok(())
}
