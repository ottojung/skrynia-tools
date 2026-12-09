use super::{Failure, Fake, ID, WASM, handle, req, status};

#[test]
fn unauthorized_or_malformed_never_mutates() {
    let repo = Fake::default();
    let mut bad = req(0, WASM);
    bad[0] ^= 1;
    assert_eq!(status(&handle(&repo, &bad)), Failure::Denied as i32);
    assert_eq!(
        status(&handle(&repo, &req(2, &[]))),
        Failure::Invalid as i32
    );
    assert_eq!(
        status(&handle(&repo, &req(0, b"not wasm"))),
        Failure::Invalid as i32
    );
    repo.bad_verifier.set(true);
    assert_eq!(
        status(&handle(&repo, &req(0, WASM))),
        Failure::Denied as i32
    );
    assert!(repo.events.borrow().is_empty());
}

#[test]
fn invalidation_failure_prevents_publish_and_releases_lease() {
    let repo = Fake::default();
    repo.fail_invalidate.set(true);
    assert_eq!(
        status(&handle(&repo, &req(0, WASM))),
        Failure::Uncertain as i32
    );
    assert_eq!(*repo.events.borrow(), ["invalidate"]);
    assert!(!repo.locked.get());
    assert!(repo.files.borrow().is_empty());
}

#[test]
fn busy_and_missing_are_not_success() {
    let repo = Fake::default();
    repo.locked.set(true);
    assert_eq!(status(&handle(&repo, &req(0, WASM))), Failure::Busy as i32);
    repo.locked.set(false);
    assert_eq!(
        status(&handle(&repo, &req(2, &ID))),
        Failure::Missing as i32
    );
    assert!(repo.events.borrow().is_empty());
}
