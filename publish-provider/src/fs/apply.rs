//! Apply one publication key under the exclusively provider-owned output root.

use super::fd::sync_dir;
use super::{abi, change, dest, node};
use std::os::fd::OwnedFd;

pub(super) fn publish_to(
    root: &OwnedFd,
    staging: &OwnedFd,
    parts: &[String],
    source: OwnedFd,
) -> super::Outcome {
    let (dir, name) = match dest::parent(root, parts, true) {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(abi::INTERNAL),
        Err(code) => return Ok(code),
    };
    if let Err(code) = node::managed_or_absent(&dir, &name) {
        return Ok(code);
    }
    if let Err(code) = change::replace(staging, &dir, &name, source) {
        return Ok(code);
    }
    sync_dir(&dir)
        .and_then(|()| sync_dir(staging))
        .map_err(|_| super::Unknown)?;
    Ok(abi::OK)
}

pub(super) fn unpublish_from(root: &OwnedFd, parts: &[String]) -> super::Outcome {
    let (dir, name) = match dest::parent(root, parts, false) {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(abi::OK),
        Err(code) => return Ok(code),
    };
    if let Err(code) = node::managed_or_absent(&dir, &name) {
        return Ok(code);
    }
    if let Err(code) = change::remove(&dir, &name) {
        return Ok(code);
    }
    sync_dir(&dir).map_err(|_| super::Unknown)?;
    Ok(abi::OK)
}
