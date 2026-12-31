use super::*;

#[test]
fn grant_created_after_objects_has_correct_indexed_usage() {
    let (mut t, token) = populated();
    let g = t.grant(&token, spec("antonina/*", 1, 1));
    let u = t.issue(&g);
    let m = &t.f.metadata;
    assert_eq!(
        m.inspect(&g.id, &u.user_token).unwrap(),
        t.state.inspect(&g.id, &u.user_token).unwrap()
    );
    assert_eq!(
        m.create(&u.user_token, "antonina/new", &version(m, b"x")),
        denied(Denial::QuotaExceeded)
    );
    t.state.revoke_grant(&g.id, &g.issuer_token).unwrap();
    m.revoke_grant(&g.id, &g.issuer_token).unwrap();
    t.check();
}
