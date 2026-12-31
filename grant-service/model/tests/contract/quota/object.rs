use super::*;

#[test]
fn object_quota_counts_replacement_not_sum_and_delete_can_reduce_overage() {
    let mut f = Fixture::new();
    let (g, t) = f.root_child("x.*", &Operation::ALL, 2048 + 512 + 4, 1);
    let m = f.state.create(&t.user_token, "x.a", b"1234").unwrap();
    assert_eq!(
        f.usage(&g, &t),
        Usage {
            bytes: 2564,
            objects: 1
        }
    );
    assert_eq!(
        f.state.create(&t.user_token, "x.b", b""),
        Err(Error::QuotaExceeded)
    );
    assert_eq!(
        f.state.modify(&t.user_token, "x.a", None, b"12345"),
        Err(Error::QuotaExceeded)
    );
    let smaller = f
        .state
        .modify(&t.user_token, "x.a", Some(&m.sha256), b"12")
        .unwrap();
    assert_eq!(f.usage(&g, &t).bytes, 2562);
    f.state
        .modify(&f.token.user_token, "x.a", None, b"much larger")
        .unwrap();
    assert!(f.usage(&g, &t).bytes > 2564);
    assert_eq!(
        f.state
            .modify(&t.user_token, "x.a", Some(&smaller.sha256), b""),
        Err(Error::ContentMismatch)
    );
    f.state.delete(&t.user_token, "x.a", None).unwrap();
    assert_eq!(
        f.usage(&g, &t),
        Usage {
            bytes: 2048,
            objects: 0
        }
    );
}
