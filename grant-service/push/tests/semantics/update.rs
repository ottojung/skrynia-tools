use super::*;

#[test]
fn rejected_updates_are_named_and_leave_state_unchanged() {
    let mut f = F::new();
    let c = PushConfig::default();
    f.add("x/*", "https://push.example.com/a", None, &c)
        .unwrap();
    let b = f
        .add("x/*", "https://push.example.com/b", None, &c)
        .unwrap();
    let before = f.push.subscriptions[&b.id].clone();
    let mut bad_keys = f.keys();
    bad_keys.auth = "a".into();
    for (endpoint, keys, error) in [
        // Another subscription already has this endpoint.
        (Some("https://push.example.com/a"), None, "endpoint_in_use"),
        (
            Some("http://push.example.com/c"),
            None,
            "invalid_subscription",
        ),
        (None, Some(bad_keys), "invalid_subscription"),
    ] {
        let endpoint = endpoint.map(String::from);
        let result = f.push.update(&b.id, &b.capability, endpoint, keys);
        assert_eq!(result.unwrap_err_name(), error);
        let after = &f.push.subscriptions[&b.id];
        assert_eq!(after.endpoint, before.endpoint);
        assert_eq!(after.keys, before.keys);
    }
    f.push.validate(&f.grants).unwrap();
}
