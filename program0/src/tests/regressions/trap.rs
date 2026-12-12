//! A trapped child must not orphan P0 resources.
use super::{alloc, entry, fake, support};

#[test]
fn trapped_child_releases_nothing_and_next_request_succeeds() {
    // P0 releases its owner slot, the registry lease and its private RAM
    // descriptor BEFORE eval and performs no post-eval cleanup.
    let id = [0x33u8; 32];
    let (i, o, _) = support::seed(&id, b"guest", b"x");
    let fds_before = fake::inspect(|b| b.fds.len());
    fake::S.with(|s| s.borrow_mut().eval_result = -5);
    assert_eq!(entry::skrynia_main(i, o), -5);
    fake::inspect(|b| {
        assert_eq!(b.eval_calls, 1);
        let meta = &b.ram[alloc::META_AT as usize..(alloc::META_AT + alloc::SLOTS) as usize];
        assert!(meta.iter().all(|&byte| byte == alloc::FREE as u8));
        assert_eq!(b.ram[alloc::LOCK_AT as usize], 0);
        // Every descriptor P0 opened (its private RAM) is closed: only the
        // seed fixture fds predate the request.
        for fd in fds_before..b.fds.len() {
            assert!(b.get(fd as i32).is_none());
        }
    });
    fake::S.with(|s| s.borrow_mut().eval_result = 0);
    let (i, o) = fake::request([&id[..], b"y"].concat());
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|b| {
        assert_eq!(b.eval_calls, 2);
        assert_eq!(b.eval_code, b"guest");
    });
}
