use super::*;

#[test]
fn new_subscription_needs_a_token_and_valid_events() {
    let mut f = F::new();
    let c = PushConfig::default();
    let request = f.request("x/*", "https://push.example.com/no-token");
    assert_eq!(
        f.send(request, &c).unwrap_err_name(),
        "grant_user_token_required"
    );
    assert!(f.push.subscriptions.is_empty());

    // Empty, duplicate and unknown event sets are refused before creation.
    for events in [
        Some(vec![]),
        Some(vec!["create".into(), "create".into()]),
        Some(vec!["unknown".into()]),
    ] {
        assert_eq!(
            f.add("x/*", "https://push.example.com/bad-events", events, &c)
                .unwrap_err_name(),
            "invalid_subscription"
        );
    }
    assert!(f.push.subscriptions.is_empty());
}

#[test]
fn full_table_refuses_before_charging_the_grant() {
    let tiny = PushConfig {
        max_subscriptions: 1,
        max_outbox: 10,
    };
    let mut g = F::new();
    g.add("x/*", "https://push.example.com/first", None, &tiny)
        .unwrap();
    assert_eq!(
        g.add("x/*", "https://push.example.com/second", None, &tiny)
            .unwrap_err_name(),
        "subscriptions_full"
    );
    assert_eq!(g.push.subscriptions.len(), 1);
    let root = g.grants.inspect(&g.root_id, &g.token).unwrap();
    assert_eq!(root.usage.objects, 1);
    g.push.validate(&g.grants).unwrap();
}
