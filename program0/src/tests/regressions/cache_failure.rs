use super::{alloc, entry, fake, repository, support};

#[test]
fn cache_read_failure_falls_back_to_durable_program() {
    let id = [0x51; 32];
    let (i, o, _) = support::seed(&id, b"durable", b"");
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::S.with(|s| s.borrow_mut().ram_read_error = true);
    let (i, o) = fake::request(id.to_vec());
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|s| {
        assert_eq!(s.eval_calls, 2);
        assert_eq!(s.eval_code, b"durable");
        assert_eq!(s.ram[alloc::LOCK_AT as usize], 0);
    });
}

#[test]
fn interrupted_cache_refill_is_invalid_but_durable_code_still_runs() {
    let id = [0x52; 32];
    let (i, o, _) = support::seed(&id, b"durable", b"");
    fake::S
        .with(|s| s.borrow_mut().ram_write_error_at = Some(repository::INITIAL_END as usize + 58));
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|s| {
        assert_eq!(s.eval_code, b"durable");
        assert_eq!(s.ram[alloc::LOCK_AT as usize], 0);
    });
    fake::S.with(|s| {
        let mut s = s.borrow_mut();
        s.ram_write_error_at = None;
        s.files[0].1 = b"replacement".to_vec();
    });
    let (i, o) = fake::request(id.to_vec());
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|s| {
        assert_eq!(s.eval_calls, 2);
        assert_eq!(s.eval_code, b"replacement");
    });
}
