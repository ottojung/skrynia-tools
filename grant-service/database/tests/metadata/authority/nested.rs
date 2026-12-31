use super::*;

#[test]
fn nested_grants_and_extra_credentials_match_model() {
    let mut t = Twin::new();
    let mut parent = t.f.user.user_token.clone();
    let mut chain = vec![];
    for scope in ["app*", "app/*", "app/key"] {
        let g = t.grant(&parent, spec(scope, 100_000, 10));
        let first = t.issue(&g);
        let second = t.issue(&g);
        t.check();
        let (id, issuer) = (&g.id, &g.issuer_token);
        t.state
            .revoke_credential(id, issuer, &second.user_id)
            .unwrap();
        let revoked = t.f.metadata.revoke_user(id, issuer, &second.user_id);
        revoked.unwrap();
        t.grants.push((g.id.clone(), first.user_token.clone()));
        t.check();
        parent = first.user_token;
        chain.push(g);
    }
    let top = &chain[0];
    t.state.revoke_grant(&top.id, &top.issuer_token).unwrap();
    let m = &t.f.metadata;
    m.revoke_grant(&top.id, &top.issuer_token).unwrap();
    let below = t.grants.split_off(1);
    let m = &t.f.metadata;
    for (id, token) in &below {
        assert_eq!(m.inspect(id, token), denied(Denial::InvalidUserToken));
    }
    t.check();
}
