use super::{fake, repository, support};

#[test]
fn wide_negative_read_write_status_fails_closed() {
    let (_, _, _) = support::setup(vec![(
        String::from("user/programs/blob/a.bin"),
        vec![1, 2, 3],
    )]);
    let mut open = support::path_frame(1, "user/programs/blob/a.bin");
    open.extend_from_slice(&support::word(1));
    let fd = support::code(&support::call(&open)) as u32;
    fake::set_read_result(-4294967296);
    let mut rd = vec![2u8];
    rd.extend_from_slice(&support::word(fd));
    rd.extend_from_slice(&support::word(1));
    assert_eq!(support::code(&support::call(&rd)), -3);
    fake::S.with(|s| s.borrow_mut().read_result = None);
    fake::set_write_result(-4294967296);
    let mut wr = vec![3u8];
    wr.extend_from_slice(&support::word(fd));
    wr.extend_from_slice(&support::word(1));
    wr.push(9);
    assert_eq!(support::code(&support::call(&wr)), -3);
}

#[test]
fn wide_negative_code_read_fails_closed() {
    let id = [0x3Cu8; repository::ID_LEN];
    let path = String::from_utf8_lossy(&repository::path(&id)).into_owned();
    let (_, _, ram) = fake::seed(vec![], vec![(path, vec![1, 2, 3])]);
    repository::ensure(ram).expect("cache region");
    fake::set_read_result(-4294967296);
    assert_eq!(repository::load(ram, 0, &id), Err(-3));
    fake::inspect(|s| assert_eq!(s.ram[super::alloc::LOCK_AT as usize], 0));
}

#[test]
fn id_read_error_is_not_misreported_as_malformed_input() {
    for (read_error, expected) in [(-7, -7), (-4294967296, -3)] {
        let (i, o, _) = support::seed(&[0x11; 32], b"guest", b"x");
        fake::set_read_result(read_error);
        assert_eq!(super::entry::skrynia_main(i, o), expected);
        fake::inspect(|s| assert_eq!(s.eval_calls, 0));
    }
}
