use super::*;

#[test]
fn root_revocation_invalidates_subtree_but_never_objects_or_regenerates_on_request() {
    let mut f = Fixture::new();
    let (_, child) = f.root_child("x.*", &Operation::ALL, 100_000, 100);
    f.state
        .create(&child.user_token, "x.a", b"retained")
        .unwrap();
    f.state
        .sponsor_subscription(&child.user_token, "x.a", "s1")
        .unwrap();
    assert_eq!(
        f.state
            .revoke_grant(&f.root.id, &f.root.issuer_token)
            .unwrap(),
        vec!["s1"]
    );
    assert_eq!(
        f.state.create(&child.user_token, "x.b", b"x"),
        Err(Error::InvalidUserToken)
    );
    assert_eq!(
        f.state.create(&f.token.user_token, "x.b", b"x"),
        Err(Error::InvalidUserToken)
    );
    assert_eq!(f.state.get("x.a").unwrap().sha256, digest(b"retained"));
    assert!(f.state.root_for_local_operator().is_none());
    let new = f.state.startup(&mut f.random).unwrap().unwrap();
    assert_ne!(new.id, f.root.id);
    assert_ne!(new.issuer_token, f.root.issuer_token);
    assert_eq!(f.state.get("x.a").unwrap().sha256, digest(b"retained"));
}
