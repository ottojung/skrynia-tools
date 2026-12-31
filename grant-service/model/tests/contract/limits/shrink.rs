use super::*;

#[test]
fn grant_over_its_own_budget_can_only_shrink() {
    let mut f = Fixture::new();
    let token = f.token.user_token.clone();
    let (g, t) = f.root_child("x.*", &Operation::ALL, 1, 1);
    let view = f.state.inspect(&g.id, &t.user_token).unwrap();
    assert_eq!(view.max_bytes, Some(1));
    assert_eq!(view.usage.bytes, 2048);
    assert_eq!(
        f.state.create(&t.user_token, "x.a", b""),
        Err(Error::QuotaExceeded)
    );
    assert_eq!(
        f.state
            .issue_credential(&g.id, &g.issuer_token, &mut f.random),
        Err(Error::QuotaExceeded)
    );
    assert_eq!(
        f.state
            .create_grant(&t.user_token, spec(1, 1), &mut f.random),
        Err(Error::QuotaExceeded)
    );
    f.state.create(&token, "x.a", b"data").unwrap();
    assert_eq!(
        f.state.list(&t.user_token, "x.*", 1, None).unwrap().keys,
        vec!["x.a"]
    );
    assert_eq!(
        f.state.modify(&t.user_token, "x.a", None, b""),
        Err(Error::QuotaExceeded)
    );
    f.state.delete(&t.user_token, "x.a", None).unwrap();
    assert_eq!(f.usage(&g, &t).bytes, 2048);
    f.state.validate().unwrap();
}
