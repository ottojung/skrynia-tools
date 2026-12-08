use super::{Failure, Fake, ID, WASM, handle, req, status};

#[test]
fn failed_publish_is_not_success_and_cache_was_invalidated() {
    let repo = Fake::default();
    repo.files.borrow_mut().insert(ID, WASM.to_vec());
    repo.fail_publish.set(true);
    let input = [&ID[..], WASM].concat();
    assert_eq!(
        status(&handle(&repo, &req(1, &input))),
        Failure::Uncertain as i32
    );
    assert_eq!(*repo.events.borrow(), ["invalidate", "publish"]);
    assert!(!repo.locked.get());
}

#[test]
fn failed_unlock_reports_uncertain_outcome() {
    let repo = Fake::default();
    repo.fail_unlock.set(true);
    assert_eq!(
        status(&handle(&repo, &req(0, WASM))),
        Failure::Uncertain as i32
    );
    assert!(repo.files.borrow().contains_key(&ID));
}
