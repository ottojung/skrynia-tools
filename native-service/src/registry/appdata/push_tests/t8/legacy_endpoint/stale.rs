//! A stale v1 target deleted by prune is a new subscriber, not a replacement.
use super::{Disk, MemDisk, SUB_KEY, caps, fill_subs, push};

#[test]
fn stale_target_deleted_by_prune_cannot_add_65th_active_subscriber() {
    let disk = MemDisk::default();
    let (writer, _, _) = caps();
    let ns = crate::read_cap(&writer);
    fill_subs(&disk);
    let (target, grant) = ([65u8; 32], [66u8; 32]);
    // v1 record with an unresolvable grant: prune removes it as stale.
    let mut bytes = vec![1u8];
    bytes.extend_from_slice(&crate::hash_bytes(&[99u8; 32]));
    bytes.extend_from_slice(&1u64.to_le_bytes());
    bytes.extend_from_slice(&crate::hash_bytes(&target));
    bytes.extend_from_slice(b"stale-endpoint");
    disk.write_atomic(&push::sub_path("d", &ns, SUB_KEY, &target), &bytes)
        .unwrap();
    push::issue_grant::<MemDisk, crate::NoLock>(
        &disk,
        &crate::NoLock,
        "d",
        &push::Kind::Subscribe,
        &writer,
        &grant,
        SUB_KEY,
        &crate::hash_bytes(&target),
    )
    .unwrap();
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
}
