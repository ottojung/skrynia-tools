pub mod call;
pub mod disk_atom;
pub mod disk_ls;
pub mod disk_read;
pub mod disk_rm;
pub mod disk_write;
mod dispatch;
pub mod replies;
pub mod wire;

#[test]
fn exact_payload_enforces_count_body_and_limit() {
    assert_eq!(wire::exact_payload(2, &[1, 2], 2), Ok(2));
    assert_eq!(wire::exact_payload(0, &[], 2), Ok(0));
    assert_eq!(wire::exact_payload(-7, &[1], 2), Err(-7));
    assert_eq!(wire::exact_payload(1, &[1, 2], 2), Err(-1));
    assert_eq!(wire::exact_payload(2, &[1], 2), Err(-1));
    assert_eq!(wire::exact_payload(3, &[1, 2, 3], 2), Err(-1));
    assert_eq!(wire::scalar_reply(Ok((-8, vec![]))), Ok(-8));
    assert_eq!(wire::scalar_reply(Ok((-8, vec![1]))), Err(-3));
    assert_eq!(wire::scalar_reply(Ok((5, vec![1]))), Err(-3));
    assert_eq!(wire::scalar_reply(Err(-77)), Err(-77));
    let mut out = [0xa5; 2];
    assert_eq!(wire::copy_exact(1, &[1, 2], &mut out), Err(-1));
    assert_eq!(out, [0xa5; 2]);
    assert_eq!(wire::copy_exact(2, &[1, 2], &mut out), Ok(()));
    assert_eq!(out, [1, 2]);
}

#[test]
fn wire_codes_are_reachable() {
    let codes = [
        wire::READ,
        wire::NEXT_ENTRY,
        wire::TRY_LOCK,
        wire::RELEASE_LOCK,
    ];
    assert!(codes.iter().all(|&c| c != 0));
    const { assert!(wire::E_NOENT < 0) };
    assert!(wire::is_missing(wire::E_NOENT));
}

#[test]
fn sibling_helpers_are_reachable() {
    let req = vec![wire::MKDIR];
    assert_eq!(call::call(&req), call::call_with_capacity(&req, 8));
    assert_eq!(disk_read::read_all("user/missing"), Ok(None));
    assert_eq!(disk_rm::remove("user/missing"), Ok(()));
}
