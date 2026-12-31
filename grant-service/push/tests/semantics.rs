use base64ct::{Base64UrlUnpadded, Encoding};
use skrynia_grant_model::{GrantSpec, Operation, Random, Result as ModelResult, State};
use skrynia_grant_push::*;

#[derive(Default)]
struct Entropy(u64);
impl Random for Entropy {
    fn fill(&mut self, out: &mut [u8]) -> ModelResult<()> {
        self.0 += 1;
        out.fill(0);
        out[..8].copy_from_slice(&self.0.to_le_bytes());
        Ok(())
    }
}
struct F {
    grants: State,
    push: PushState,
    r: Entropy,
    token: String,
    root_id: String,
}
impl F {
    fn new() -> Self {
        let mut r = Entropy::default();
        let mut grants = State::default();
        let root = grants.startup(&mut r).unwrap().unwrap();
        let user = grants
            .issue_credential(&root.id, &root.issuer_token, &mut r)
            .unwrap();
        let mut push = PushState::default();
        push.startup(&mut r).unwrap();
        Self {
            grants,
            push,
            r,
            token: user.user_token,
            root_id: root.id,
        }
    }
    fn keys(&self) -> Keys {
        Keys {
            p256dh: self.push.vapid.as_ref().unwrap().public_key.clone(),
            auth: Base64UrlUnpadded::encode_string(&[7; 16]),
        }
    }
    fn add(
        &mut self,
        scope: &str,
        endpoint: &str,
        events: Option<Vec<String>>,
        cfg: &PushConfig,
    ) -> Result<SubscribeResult, PushError> {
        let keys = self.keys();
        self.push.subscribe(
            &mut self.grants,
            Some(&self.token),
            scope,
            events,
            endpoint,
            keys,
            None,
            &mut self.r,
            cfg,
        )
    }
}
#[test]
fn key_validation_and_no_allowlist() {
    let f = F::new();
    assert!(valid_keys(&f.keys()));
    let mut k = f.keys();
    k.auth = "a".into();
    assert!(!valid_keys(&k));
    k = f.keys();
    k.p256dh = Base64UrlUnpadded::encode_string(&[4; 65]);
    assert!(!valid_keys(&k));
    for endpoint in [
        "https://push.example.com/a",
        "https://different.example.net/a",
    ] {
        assert!(parse_endpoint(endpoint).is_some());
    }
    for endpoint in [
        "http://push.example.com/a",
        "https://127.0.0.1/a",
        "https://localhost/a",
        "https://user@push.example.com/a",
    ] {
        assert!(parse_endpoint(endpoint).is_none());
    }
}
#[test]
fn subscription_scope_and_quota() {
    let mut f = F::new();
    let g = f
        .grants
        .create_grant(
            &f.token,
            GrantSpec {
                locations: "alice/*".into(),
                operations: vec![Operation::Subscribe],
                max_bytes: 6144,
                max_objects: 1,
            },
            &mut f.r,
        )
        .unwrap();
    let t = f
        .grants
        .issue_credential(&g.id, &g.issuer_token, &mut f.r)
        .unwrap()
        .user_token;
    let k = f.keys();
    let c = PushConfig::default();
    assert_eq!(
        f.push
            .subscribe(
                &mut f.grants,
                Some(&t),
                "bob/*",
                None,
                "https://push.example.com/a",
                k.clone(),
                None,
                &mut f.r,
                &c
            )
            .unwrap_err_name(),
        "location_not_authorized"
    );
    let a = f
        .push
        .subscribe(
            &mut f.grants,
            Some(&t),
            "alice/*",
            None,
            "https://push.example.com/a",
            k.clone(),
            None,
            &mut f.r,
            &c,
        )
        .unwrap();
    assert_eq!(f.grants.inspect(&g.id, &t).unwrap().usage.bytes, 6144);
    assert_eq!(
        f.push
            .subscribe(
                &mut f.grants,
                Some(&t),
                "alice/a",
                None,
                "https://push.example.com/b",
                k,
                None,
                &mut f.r,
                &c
            )
            .unwrap_err_name(),
        "grant_quota_exceeded"
    );
    f.push.validate(&f.grants).unwrap();
    f.push
        .unsubscribe(&mut f.grants, &a.id, &a.capability)
        .unwrap();
    assert_eq!(f.grants.inspect(&g.id, &t).unwrap().usage.bytes, 2048);
    f.push.validate(&f.grants).unwrap();
}
trait ErrName {
    fn unwrap_err_name(self) -> &'static str;
}
impl<T> ErrName for Result<T, PushError> {
    fn unwrap_err_name(self) -> &'static str {
        match self {
            Err(e) => e.name(),
            Ok(_) => panic!("expected rejection"),
        }
    }
}
#[test]
fn refresh_rotates_capability_and_patch_is_partial() {
    let mut f = F::new();
    let c = PushConfig::default();
    let k = f.keys();
    let a = f
        .add("x/*", "https://push.example.com/a", None, &c)
        .unwrap();
    assert_eq!(
        f.add("x/*", "https://push.example.com/a", None, &c)
            .unwrap_err_name(),
        "capability_required"
    );
    let b = f
        .push
        .subscribe(
            &mut f.grants,
            None,
            "x/*",
            None,
            "https://push.example.com/a",
            k.clone(),
            Some(&a.capability),
            &mut f.r,
            &c,
        )
        .unwrap();
    assert_eq!(a.id, b.id);
    assert!(b.deduped);
    assert_ne!(a.capability, b.capability);
    assert_eq!(
        f.push
            .update(&a.id, &a.capability, None, Some(k.clone()))
            .unwrap_err_name(),
        "invalid_capability"
    );
    assert_eq!(
        f.push
            .update(&a.id, &b.capability, None, None)
            .unwrap_err_name(),
        "nothing_to_update"
    );
    f.push
        .update(
            &a.id,
            &b.capability,
            Some("https://push.example.com/new".into()),
            None,
        )
        .unwrap();
    assert_eq!(f.push.subscriptions[&a.id].keys, k);
    assert_eq!(
        f.grants
            .inspect(&f.root_id, &f.token)
            .unwrap()
            .usage
            .objects,
        1
    );
    f.push.validate(&f.grants).unwrap();
}
#[test]
fn coalescing_and_generation_nonreuse() {
    let mut f = F::new();
    let c = PushConfig {
        max_subscriptions: 100,
        max_outbox: 1,
    };
    let a = f
        .add(
            "x/*",
            "https://push.example.com/a",
            Some(vec!["create".into(), "replace".into()]),
            &c,
        )
        .unwrap();
    let b = f
        .add("y/*", "https://push.example.com/b", None, &c)
        .unwrap();
    f.push.enqueue("x/a", Event::Delete, &c).unwrap();
    assert!(f.push.outbox.is_empty());
    f.push.enqueue("x/a", Event::Create, &c).unwrap();
    let g = f.push.outbox[&a.id].generation;
    f.push.enqueue("x/b", Event::Replace, &c).unwrap();
    assert!(f.push.outbox[&a.id].generation > g);
    let g = f.push.outbox[&a.id].generation;
    assert_eq!(
        f.push.enqueue("y/a", Event::Create, &c).unwrap_err_name(),
        "outbox_full"
    );
    assert!(!f.push.outbox.contains_key(&b.id));
    f.push.outbox.remove(&a.id);
    f.push.enqueue("x/a", Event::Create, &c).unwrap();
    assert!(f.push.outbox[&a.id].generation > g);
    f.push.validate(&f.grants).unwrap();
}
#[test]
fn malformed_or_orphaned_snapshot_is_rejected() {
    let mut f = F::new();
    let c = PushConfig::default();
    let a = f
        .add("x/*", "https://push.example.com/a", None, &c)
        .unwrap();
    f.push.enqueue("x/a", Event::Create, &c).unwrap();
    let mut p = f.push.clone();
    p.outbox.get_mut(&a.id).unwrap().generation = 0;
    assert!(p.validate(&f.grants).is_err());
    let mut p = f.push.clone();
    p.subscriptions.get_mut(&a.id).unwrap().locations = "bad//key".into();
    assert!(p.validate(&f.grants).is_err());
    f.grants.remove_subscription(&a.id).unwrap();
    assert!(f.push.validate(&f.grants).is_err());
    f.push.reap_revoked(&[a.id]).unwrap();
    f.push.validate(&f.grants).unwrap();
}

#[test]
fn endpoint_policy_refuses_special_use_suffixes_trailing_dot_and_ip_literals() {
    for endpoint in [
        "https://push.example.com/a",
        "https://push.example.com:8443/a",
        "https://sub.push.vau.place/a",
    ] {
        assert!(parse_endpoint(endpoint).is_some(), "{endpoint}");
    }
    for endpoint in [
        "",
        "ftp://push.example.com/a",
        "https://push.example/a",
        "https://push.internal/a",
        "https://push.local/a",
        "https://push.localhost/a",
        "https://push.test/a",
        "https://push.invalid/a",
        "https://push.example.com./a",
        "https://localhost/a",
        "https://192.168.0.1/a",
        "https://[::1]/a",
        "https://[2001:db8::1]/a",
        "https://user:pass@push.example.com/a",
    ] {
        assert!(parse_endpoint(endpoint).is_none(), "{endpoint}");
    }
}

#[test]
fn rejected_subscriptions_and_updates_are_named_and_leave_state_unchanged() {
    let mut f = F::new();
    let k = f.keys();
    let c = PushConfig::default();

    // A brand-new subscription needs a grant user token.
    assert_eq!(
        f.push
            .subscribe(
                &mut f.grants,
                None,
                "x/*",
                None,
                "https://push.example.com/no-token",
                k.clone(),
                None,
                &mut f.r,
                &c
            )
            .unwrap_err_name(),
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

    let a = f
        .add("x/*", "https://push.example.com/a", None, &c)
        .unwrap();
    let b = f
        .add("x/*", "https://push.example.com/b", None, &c)
        .unwrap();

    // Default and explicitly sorted events describe the same subscription.
    let all = Some(vec!["replace".into(), "delete".into(), "create".into()]);
    let deduped = f
        .push
        .subscribe(
            &mut f.grants,
            None,
            "x/*",
            all,
            "https://push.example.com/a",
            k.clone(),
            Some(&a.capability),
            &mut f.r,
            &c,
        )
        .unwrap();
    assert_eq!(deduped.id, a.id);
    assert!(deduped.deduped);

    // Updating one subscription onto another's endpoint is refused.
    let endpoint_before = f.push.subscriptions[&b.id].endpoint.clone();
    assert_eq!(
        f.push
            .update(
                &b.id,
                &b.capability,
                Some("https://push.example.com/a".into()),
                None,
            )
            .unwrap_err_name(),
        "endpoint_in_use"
    );
    assert_eq!(f.push.subscriptions[&b.id].endpoint, endpoint_before);

    // Invalid endpoint and invalid keys are refused without a partial update.
    let keys_before = f.push.subscriptions[&b.id].keys.clone();
    assert_eq!(
        f.push
            .update(
                &b.id,
                &b.capability,
                Some("http://push.example.com/c".into()),
                None,
            )
            .unwrap_err_name(),
        "invalid_subscription"
    );
    let mut bad_keys = k;
    bad_keys.auth = "a".into();
    assert_eq!(
        f.push
            .update(&b.id, &b.capability, None, Some(bad_keys))
            .unwrap_err_name(),
        "invalid_subscription"
    );
    assert_eq!(f.push.subscriptions[&b.id].endpoint, endpoint_before);
    assert_eq!(f.push.subscriptions[&b.id].keys, keys_before);
    f.push.validate(&f.grants).unwrap();

    // A full table refuses a new subscription before charging the grant.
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
    assert_eq!(
        g.grants
            .inspect(&g.root_id, &g.token)
            .unwrap()
            .usage
            .objects,
        1
    );
    g.push.validate(&g.grants).unwrap();
}
