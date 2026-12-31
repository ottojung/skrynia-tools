use super::*;

#[test]
fn delegate_limits_are_positive_safe_integers() {
    const UNSAFE: u64 = 9_007_199_254_740_992;
    let mut entropy = Entropy::default();
    let (state, token) = root(&mut entropy);
    let mut delegate = |max_bytes, max_objects| {
        let req = Request::Delegate(Delegation {
            token: token.clone(),
            locations: "x.*".into(),
            operations: vec![Operation::Create],
            max_bytes,
            max_objects,
        });
        plan(&state, req, &[], &mut entropy, |_| Ok(None)).unwrap()
    };
    for (bytes, objects) in [(0, 1), (1, 0), (UNSAFE, 1), (1, UNSAFE)] {
        let p = delegate(bytes, objects);
        assert_eq!(
            unpack(&p.reply).0["error"],
            "invalid_grant_limits",
            "maxBytes {bytes} maxObjects {objects}"
        );
        assert!(p.mutation.is_none());
    }
    let p = delegate(1, 1);
    assert_eq!(unpack(&p.reply).0["ok"], true);
    assert!(p.mutation.is_some());
}
