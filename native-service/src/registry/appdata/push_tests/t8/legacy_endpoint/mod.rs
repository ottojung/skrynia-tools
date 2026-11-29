mod preserve;
mod quota;
mod replacement;
mod skip;
mod stale;
use super::{Disk, MemDisk, SUB_KEY, caps, fill_subs, push, seed_sender};

pub(super) fn grant_to(disk: &MemDisk, sub: &[u8; 32], grant: &[u8; 32]) {
    let (writer, _, _) = caps();
    push::issue_grant::<MemDisk, crate::NoLock>(
        disk,
        &crate::NoLock,
        "d",
        &push::Kind::Subscribe,
        &writer,
        grant,
        SUB_KEY,
        &crate::hash_bytes(sub),
    )
    .unwrap();
}
