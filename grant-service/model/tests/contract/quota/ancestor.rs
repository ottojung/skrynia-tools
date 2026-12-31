use super::*;

#[test]
fn ancestor_quota_and_overlapping_independent_grants() {
    let mut f = Fixture::new();
    let (p, pt) = f.root_child("x.*", &Operation::ALL, 2048 * 2 + 512 + 1, 1);
    let (c, ct) = f.child(&pt.user_token, "x.*", &Operation::ALL, 100_000, 100);
    let (overlap, ot) = f.root_child("x.*", &Operation::ALL, 2048, 1);
    f.state.create(&ct.user_token, "x.a", b"x").unwrap();
    assert_eq!(
        f.usage(&p, &pt),
        Usage {
            bytes: 4609,
            objects: 1
        }
    );
    assert_eq!(
        f.usage(&c, &ct),
        Usage {
            bytes: 2561,
            objects: 1
        }
    );
    assert_eq!(
        f.usage(&overlap, &ot),
        Usage {
            bytes: 2561,
            objects: 1
        }
    );
    assert_eq!(
        f.state.create(&ct.user_token, "x.b", b"x"),
        Err(Error::QuotaExceeded)
    );
    // Root may mutate overlapping keys regardless of unrelated child limits.
    f.state.create(&f.token.user_token, "x.b", b"x").unwrap();
    assert_eq!(f.usage(&p, &pt).objects, 2);
    f.state.delete(&ct.user_token, "x.b", None).unwrap();
    assert_eq!(f.usage(&p, &pt).objects, 1);
}
