use super::*;

#[test]
fn listing_is_scope_filtered_sorted_paginated_and_not_creator_based() {
    let mut f = Fixture::new();
    let (_, l) = f.root_child("x.*", &[Operation::List], 100_000, 100);
    for k in ["x.c", "x.a", "y.a", "x.b"] {
        f.state.create(&f.token.user_token, k, b"x").unwrap();
    }
    let page = f.state.list(&l.user_token, "x.*", 2, None).unwrap();
    assert_eq!(page.keys, vec!["x.a", "x.b"]);
    assert_eq!(page.next, Some("x.b".into()));
    let next = f
        .state
        .list(&l.user_token, "x.*", 2, page.next.as_deref())
        .unwrap();
    assert_eq!(next.keys, vec!["x.c"]);
    assert_eq!(next.next, None);
    assert_eq!(
        f.state.list(&l.user_token, "*", 2, None),
        Err(Error::OutsideScope)
    );
    assert!(
        f.state
            .list(&l.user_token, "", 2, None)
            .unwrap()
            .keys
            .is_empty()
    );
}
