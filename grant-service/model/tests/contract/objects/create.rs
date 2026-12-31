use super::*;

#[test]
fn create_modify_delete_are_independent_and_reads_public() {
    let mut f = Fixture::new();
    let (_, c) = f.root_child("feedback.*", &[Operation::Create], 10_000, 4);
    let m = f.state.create(&c.user_token, "feedback.a", b"abc").unwrap();
    assert_eq!(f.state.get("feedback.a").unwrap(), &m);
    assert_eq!(
        f.state.create(&c.user_token, "feedback.a", b"overwrite"),
        Err(Error::ObjectExists)
    );
    assert_eq!(
        f.state.create(&c.user_token, "other.a", b"x"),
        Err(Error::OutsideScope)
    );
    assert_eq!(
        f.state.modify(&c.user_token, "feedback.a", None, b"x"),
        Err(Error::ForbiddenOperation)
    );
    assert_eq!(
        f.state.delete(&c.user_token, "feedback.a", None),
        Err(Error::ForbiddenOperation)
    );
    assert_eq!(
        f.state.list(&c.user_token, "feedback.*", 1, None),
        Err(Error::ForbiddenOperation)
    );
}
