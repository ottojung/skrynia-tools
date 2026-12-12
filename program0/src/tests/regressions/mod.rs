//! Regression tests for the BUSY-slot leak on rejected input and wide statuses.
mod cache_failure;
mod coherence;
mod cursor;
mod probe;
mod trap;
mod wide_status;
use super::{abi, alloc, entry, fake, repository, support};

#[test]
fn malformed_id_never_leaks_a_busy_slot() {
    fake::seed(vec![], vec![]);
    for _ in 0..(alloc::SLOTS + 2) {
        let (i, o) = fake::request(vec![0x22u8; repository::ID_LEN - 1]);
        assert_eq!(entry::skrynia_main(i, o), repository::ERR_ID);
    }
    let id = [0x77u8; 32];
    let (i, o, _r) = support::seed(&id, b"guest", b"x");
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|s| {
        let meta = &s.ram[alloc::META_AT as usize..(alloc::META_AT + alloc::SLOTS) as usize];
        assert!(meta.iter().all(|&b| b == alloc::FREE as u8));
    });
}

#[test]
fn wide_negative_guest_eval_fails_closed() {
    let id = [0x11u8; 32];
    let (i, o, _r) = support::seed(&id, b"guest", b"x");
    fake::S.with(|s| s.borrow_mut().eval_result = -4294967296);
    assert_ne!(entry::skrynia_main(i, o), 0);
}
