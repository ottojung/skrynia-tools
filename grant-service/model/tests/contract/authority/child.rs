use super::*;

#[test]
fn scope_and_operations_cannot_expand_but_child_budgets_are_not_reservations() {
    let mut f = Fixture::new();
    let (_, p) = f.root_child(
        "x.*",
        &[Operation::Create, Operation::Delegate, Operation::List],
        100_000,
        20,
    );
    let try_child = |f: &mut Fixture, locations: &str, ops: Vec<Operation>| {
        f.state.create_grant(
            &p.user_token,
            GrantSpec {
                locations: locations.into(),
                operations: ops,
                max_bytes: 1_000_000,
                max_objects: 100,
            },
            &mut f.random,
        )
    };
    assert_eq!(
        try_child(&mut f, "*", vec![Operation::Create]),
        Err(Error::OutsideScope)
    );
    assert_eq!(
        try_child(&mut f, "x.*", vec![Operation::Delete]),
        Err(Error::ForbiddenOperation)
    );
    assert_eq!(
        try_child(&mut f, "x.*", vec![Operation::Create, Operation::Create]),
        Err(Error::InvalidOperations)
    );
    let child = try_child(&mut f, "x.y*", vec![Operation::Create]).unwrap();
    assert_eq!(child.max_bytes, Some(1_000_000));
    assert_eq!(
        f.state.inspect(&child.id, &p.user_token),
        Err(Error::InvalidUserToken)
    );
}
