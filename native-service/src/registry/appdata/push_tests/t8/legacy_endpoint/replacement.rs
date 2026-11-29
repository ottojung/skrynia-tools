//! Replacing an already-active target at capacity is not a quota increase.
use super::{Disk, MemDisk, SUB_KEY, caps, fill_subs, push};

#[test]
fn active_target_replacement_still_allowed_at_capacity() {
    let disk = MemDisk::default();
    fill_subs(&disk);
    push::subscribe(
        &disk,
        &crate::NoLock,
        "d",
        &[110u8; 32],
        SUB_KEY,
        &[11u8; 32],
        b"replacement",
    )
    .unwrap();
    let (writer, _, _) = caps();
    assert_eq!(
        disk.list(&push::subs_dir("d", &crate::read_cap(&writer), SUB_KEY))
            .unwrap()
            .len(),
        push::MAX_SUBS
    );
}
