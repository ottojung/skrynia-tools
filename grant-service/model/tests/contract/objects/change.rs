use super::*;

#[test]
fn modify_and_delete_check_operation_scope_and_digest() {
    let mut f = Fixture::new();
    let root = f.token.user_token.clone();
    let m = f.state.create(&root, "feedback.a", b"abc").unwrap();
    let (_, w) = f.root_child("feedback.*", &[Operation::Modify], 10_000, 4);
    assert_eq!(
        f.state
            .modify(&w.user_token, "feedback.missing", None, b"x"),
        Err(Error::ObjectMissing)
    );
    assert_eq!(
        f.state.create(&w.user_token, "feedback.missing", b"x"),
        Err(Error::ForbiddenOperation)
    );
    let next = f
        .state
        .modify(&w.user_token, "feedback.a", Some(&m.sha256), b"new")
        .unwrap();
    assert_eq!(
        f.state
            .modify(&w.user_token, "feedback.a", Some(&m.sha256), b"stale"),
        Err(Error::ContentMismatch)
    );
    assert_eq!(f.state.get("feedback.a").unwrap(), &next);
    let (_, d) = f.root_child("feedback.a", &[Operation::Delete], 2048, 1);
    assert_eq!(
        f.state.delete(&d.user_token, "feedback.a", Some(&m.sha256)),
        Err(Error::ContentMismatch)
    );
    f.state
        .delete(&d.user_token, "feedback.a", Some(&next.sha256))
        .unwrap();
    assert_eq!(f.state.get("feedback.a"), Err(Error::ObjectMissing));
}
