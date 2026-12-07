use super::{code, fake, support};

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
    fake::S.with(|s| {
        let mut b = s.borrow_mut();
        b.read_result = None;
        b.write_result = Some(-4294967296);
    });
    let mut wr = vec![3u8];
    wr.extend_from_slice(&support::word(fd));
    wr.extend_from_slice(&support::word(1));
    wr.push(9);
    assert_eq!(support::code(&support::call(&wr)), -3);
}

#[test]
fn wide_negative_code_read_fails_closed() {
    let path = String::from_utf8_lossy(code::GUEST_PATH).into_owned();
    fake::seed(vec![], vec![(path, vec![1, 2, 3])]);
    fake::set_read_result(-4294967296);
    assert_eq!(code::load(), Err(-3));
}
