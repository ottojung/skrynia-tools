use super::{Fake, ID, WASM, handle, req, status};

#[test]
fn create_modify_delete_invalidate_before_mutation() {
    let repo = Fake::default();
    let result = handle(&repo, &req(0, WASM));
    assert_eq!(status(&result), 0);
    assert_eq!(&result[4..], &ID);
    let new_code = [WASM, &[1, 2, 3]].concat();
    assert_eq!(
        status(&handle(&repo, &req(1, &[&ID[..], &new_code].concat()))),
        0
    );
    assert_eq!(repo.files.borrow().get(&ID), Some(&new_code));
    assert_eq!(status(&handle(&repo, &req(2, &ID))), 0);
    assert!(repo.files.borrow().is_empty());
    assert_eq!(
        *repo.events.borrow(),
        [
            "invalidate",
            "publish",
            "invalidate",
            "publish",
            "invalidate",
            "delete"
        ]
    );
    assert!(!repo.locked.get());
}

#[test]
fn collision_does_not_overwrite() {
    let repo = Fake::default();
    repo.files.borrow_mut().insert(ID, vec![42]);
    assert_eq!(
        status(&handle(&repo, &req(0, WASM))),
        super::Failure::Collision as i32
    );
    assert_eq!(repo.files.borrow().get(&ID), Some(&vec![42]));
    assert!(repo.events.borrow().is_empty());
    assert!(!repo.locked.get());
}
