use super::*;

#[test]
fn root_issuer_is_not_object_authority_and_no_user_is_issued_automatically() {
    let mut f = Fixture::new();
    assert_eq!(f.root.locations, "*");
    assert_eq!(f.root.operations, Operation::ALL);
    assert_eq!(f.root.max_bytes, None);
    assert_eq!(
        f.state.create(&f.root.issuer_token, "a", b"x"),
        Err(Error::InvalidUserToken)
    );
    assert_eq!(
        f.state
            .issue_credential(&f.root.id, &f.token.user_token, &mut f.random),
        Err(Error::InvalidIssuerToken)
    );
    assert_eq!(
        f.state
            .inspect(&f.root.id, &f.token.user_token)
            .unwrap()
            .user_count,
        1
    );
    assert_eq!(f.state.startup(&mut f.random).unwrap(), None);
    assert_eq!(
        f.state.root_for_local_operator().unwrap(),
        (f.root.id.as_str(), f.root.issuer_token.as_str())
    );
}
