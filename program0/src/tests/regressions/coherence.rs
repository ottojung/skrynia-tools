use super::{alloc, entry, fake, support};

#[test]
fn unknown_ids_release_slots_without_resetting_machine() {
    let id = [0x41; 32];
    let (i, o, _) = support::seed(&id, b"one", b"");
    assert_eq!(entry::skrynia_main(i, o), 0);
    for _ in 0..(alloc::SLOTS + 2) {
        let (i, o) = fake::request(vec![0x42; 32]);
        assert!(entry::skrynia_main(i, o) < 0);
    }
    let (i, o) = fake::request(id.to_vec());
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|s| assert_eq!(s.eval_calls, 2));
}

#[test]
fn contended_reader_never_refills_cache() {
    let id = [0x41; 32];
    let (i, o, _) = support::seed(&id, b"one", b"");
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::S.with(|s| {
        let mut s = s.borrow_mut();
        s.ram[alloc::LOCK_AT as usize] = 16;
        s.ram[alloc::META_AT as usize + 15] = 1;
        s.files[0].1 = b"two".to_vec();
    });
    let (i, o) = fake::request(id.to_vec());
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|s| {
        assert_eq!(s.eval_code, b"two");
        assert_eq!(s.ram[alloc::LOCK_AT as usize], 16);
    });
    fake::S.with(|s| s.borrow_mut().ram[alloc::LOCK_AT as usize] = 0);
    let (i, o) = fake::request(id.to_vec());
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|s| assert_eq!(s.eval_code, b"one"));
}

#[test]
fn missing_program_fails_before_any_eval() {
    let id = [0x44u8; 32];
    let (i, o, _r) = fake::seed([&id[..], b"x"].concat(), vec![]);
    assert!(entry::skrynia_main(i, o) < 0);
    fake::inspect(|s| assert_eq!(s.eval_calls, 0));
}
