use super::{call, disk_rm, ops, wire};

#[test]
fn rename_cleanup_requires_definitive_kernel_rejection() {
    call::configure(None);
    call::set_status_at(wire::RENAME, 1, Ok((-5, Vec::new())));
    assert_eq!(
        disk_rm::rename_sync("user/tmp", "user/obj", "user"),
        Err(-5)
    );
    assert!(ops(&call::take_log()).contains(&wire::DELETE));
    for (reply, expected) in [
        (Ok((1, Vec::new())), -1),
        (Ok((0, vec![1])), -1),
        (Ok((-5, vec![1])), -1),
        (Err(-77), -77),
    ] {
        call::configure(None);
        call::set_status_at(wire::RENAME, 1, reply);
        assert_eq!(
            disk_rm::rename_sync("user/tmp", "user/obj", "user"),
            Err(expected)
        );
        let log = ops(&call::take_log());
        assert!(!log.contains(&wire::DELETE));
        assert!(!log.contains(&wire::SYNC));
    }
}
