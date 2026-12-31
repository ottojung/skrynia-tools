use super::*;

#[test]
fn positive_child_limits_do_not_reserve_or_waive_capacity() {
    let mut f = Fixture::new();
    let token = f.token.user_token.clone();
    for (bytes, objects) in [
        (0, 1),
        (1, 0),
        (9_007_199_254_740_992, 1),
        (1, 9_007_199_254_740_992),
    ] {
        assert_eq!(
            f.state
                .create_grant(&token, spec(bytes, objects), &mut f.random),
            Err(Error::InvalidLimits)
        );
    }
}
