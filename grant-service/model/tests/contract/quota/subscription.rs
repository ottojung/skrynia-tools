use super::*;

#[test]
fn subscription_quota_scope_and_revocation_accounting() {
    let mut f = Fixture::new();
    let (p, pt) = f.root_child("x.*", &Operation::ALL, 2048 * 2 + 4096, 1);
    let (c, ct) = f.child(&pt.user_token, "x.a*", &[Operation::Subscribe], 10_000, 10);
    assert_eq!(
        f.state.sponsor_subscription(&ct.user_token, "x.*", "s1"),
        Err(Error::OutsideScope)
    );
    f.state
        .sponsor_subscription(&ct.user_token, "x.abc", "s1")
        .unwrap();
    assert_eq!(
        f.usage(&p, &pt),
        Usage {
            bytes: 8192,
            objects: 1
        }
    );
    assert_eq!(
        f.state.sponsor_subscription(&ct.user_token, "x.abc", "s2"),
        Err(Error::QuotaExceeded)
    );
    f.state.revoke_grant(&c.id, &c.issuer_token).unwrap();
    assert_eq!(
        f.usage(&p, &pt),
        Usage {
            bytes: 2048,
            objects: 0
        }
    );
    assert_eq!(
        f.state.inspect(&c.id, &ct.user_token),
        Err(Error::InvalidUserToken)
    );
}
