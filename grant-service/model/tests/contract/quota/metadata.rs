use super::*;

#[test]
fn quota_charges_descendant_metadata_and_extra_credentials() {
    let mut f = Fixture::new();
    let (p, pt) = f.root_child("x.*", &Operation::ALL, 2048 * 2 + 128, 100);
    let (c, ct) = f.child(&pt.user_token, "x.*", &Operation::ALL, 100_000, 100);
    assert_eq!(f.usage(&p, &pt).bytes, 4096);
    let second = f
        .state
        .issue_credential(&c.id, &c.issuer_token, &mut f.random)
        .unwrap();
    assert_eq!(f.usage(&p, &pt).bytes, 4224);
    assert_eq!(
        f.state
            .issue_credential(&c.id, &c.issuer_token, &mut f.random),
        Err(Error::QuotaExceeded)
    );
    f.state
        .revoke_credential(&c.id, &c.issuer_token, &second.user_id)
        .unwrap();
    assert_eq!(
        f.state.inspect(&c.id, &second.user_token),
        Err(Error::InvalidUserToken)
    );
    assert_eq!(
        f.state.inspect(&c.id, &ct.user_token).unwrap().user_count,
        1
    );
    assert_eq!(f.usage(&p, &pt).bytes, 4096);
}
