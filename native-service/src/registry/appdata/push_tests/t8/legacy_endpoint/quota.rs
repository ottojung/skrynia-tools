//! Quota counts ACTIVE targets; a preserved legacy file is not a replacement.
use super::{Disk, MemDisk, SUB_KEY, caps, fill_subs, grant_to, push};

#[test]
fn legacy_file_at_target_cannot_add_65th_active_subscriber() {
    let disk = MemDisk::default();
    fill_subs(&disk);
    let (writer, _, _) = caps();
    let (target, grant) = ([65u8; 32], [66u8; 32]);
    let legacy = push::sub_path("d", &crate::read_cap(&writer), SUB_KEY, &target);
    disk.write_atomic(&legacy, b"legacy-unmigrated-endpoint")
        .unwrap();
    grant_to(&disk, &target, &grant);
    assert!(matches!(
        push::subscribe(
            &disk,
            &crate::NoLock,
            "d",
            &grant,
            SUB_KEY,
            &target,
            b"fresh"
        ),
        Err(push::PushErr::Quota)
    ));
    assert_eq!(
        disk.read_all(&legacy).unwrap().unwrap(),
        b"legacy-unmigrated-endpoint",
        "legacy evidence must survive the rejected subscribe"
    );
}
