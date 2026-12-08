//! Host-side deterministic tests for target-ABI P0 (fake capabilities only).
mod access;
mod arena;
mod descriptors;
mod frames;
mod hardening;
mod lock;
mod ops;
mod regressions;
mod support;
use super::{abi, alloc, code, entry, fake, invoke, repository};
use support::seed;

#[test]
fn loads_by_id_then_invokes_guest_exactly_once() {
    let id = [0x11u8; 32];
    let (i, o, _r) = seed(&id, b"guest-bytes", b"opaque");
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|b| {
        assert_eq!(b.eval_calls, 1);
        assert_eq!(b.eval_code, b"guest-bytes");
        assert_eq!(b.ram.len(), repository::CACHE_END as usize);
        let meta = &b.ram[alloc::META_AT as usize..alloc::META_END as usize];
        assert!(meta.iter().all(|&byte| byte == alloc::FREE as u8));
        assert_eq!(
            b.ram[repository::STATE_AT as usize],
            repository::VALID as u8
        );
    });
}

#[test]
fn second_invocation_serves_the_cached_bytes() {
    let id = [0x11u8; 32];
    let (i, o, _r) = seed(&id, b"guest-bytes", b"opaque");
    assert_eq!(entry::skrynia_main(i, o), 0);
    // Replace the disk file with different bytes; the valid cache wins.
    fake::S.with(|s| s.borrow_mut().files[0].1 = b"changed".to_vec());
    let (i, o) = fake::request([&id[..], b"x"].concat());
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|b| assert_eq!(b.eval_code, b"guest-bytes"));
}

#[test]
fn truncated_id_fails_before_any_eval() {
    let (i, o) = fake::request(vec![0x22u8; repository::ID_LEN - 1]);
    assert_eq!(entry::skrynia_main(i, o), repository::ERR_ID);
    fake::inspect(|s| assert_eq!(s.eval_calls, 0));
}

#[test]
fn missing_program_fails_before_any_eval() {
    let id = [0x44u8; 32];
    let (i, o, _r) = fake::seed([&id[..], b"x"].concat(), vec![]);
    assert!(entry::skrynia_main(i, o) < 0);
    fake::inspect(|s| assert_eq!(s.eval_calls, 0));
}
