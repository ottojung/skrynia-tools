use skrynia_grant_model::*;

#[derive(Default)]
struct Counter(u64);
impl Random for Counter {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<()> {
        self.0 += 1;
        bytes.fill(0);
        bytes[..8].copy_from_slice(&self.0.to_le_bytes());
        Ok(())
    }
}
struct Fixture {
    state: State,
    random: Counter,
    root: IssuedGrant,
    token: IssuedCredential,
}
impl Fixture {
    fn new() -> Self {
        let mut state = State::default();
        let mut random = Counter::default();
        let root = state.startup(&mut random).unwrap().unwrap();
        let token = state
            .issue_credential(&root.id, &root.issuer_token, &mut random)
            .unwrap();
        Self {
            state,
            random,
            root,
            token,
        }
    }
    fn child(
        &mut self,
        parent: &str,
        scope: &str,
        ops: &[Operation],
        bytes: u64,
        count: u64,
    ) -> (IssuedGrant, IssuedCredential) {
        let grant = self
            .state
            .create_grant(
                parent,
                GrantSpec {
                    locations: scope.into(),
                    operations: ops.to_vec(),
                    max_bytes: bytes,
                    max_objects: count,
                },
                &mut self.random,
            )
            .unwrap();
        let token = self
            .state
            .issue_credential(&grant.id, &grant.issuer_token, &mut self.random)
            .unwrap();
        (grant, token)
    }
    fn root_child(
        &mut self,
        scope: &str,
        ops: &[Operation],
        bytes: u64,
        count: u64,
    ) -> (IssuedGrant, IssuedCredential) {
        self.child(&self.token.user_token.clone(), scope, ops, bytes, count)
    }
}

#[test]
fn exact_historical_key_and_matcher_grammar() {
    for k in [
        "a",
        "_",
        "A9",
        "a..b",
        "a.",
        "a/b",
        "a-b",
        "apps/theorem-lab/index.html",
    ] {
        assert!(valid_key(k));
    }
    for k in ["", ".a", "a//b", "a/..", "a/.b", "a/", "a b", "a*", "ї"] {
        assert!(!valid_key(k));
    }
    assert!(valid_key(&"a".repeat(255)));
    assert!(!valid_key(&"a".repeat(256)));
    assert!(valid_scope("*") && valid_scope("") && valid_scope("a.*"));
    assert!(!valid_scope("a.*.b"));
    assert!(subset("a.b*", "a.*") && subset("a.b", "a.*"));
    assert!(subset("", "a") && subset("a", "*"));
    assert!(!subset("a*", "a.") && !subset("*", "a.*") && !subset("a", "a.*"));
    assert!(matches("a.*", "a.b") && !matches("a.*", "ab"));
}

#[test]
fn root_issuer_is_not_object_authority_and_no_user_is_issued_automatically() {
    let mut f = Fixture::new();
    assert_eq!(f.root.locations, "*");
    assert_eq!(f.root.operations, Operation::ALL);
    assert_eq!(f.root.max_bytes, None);
    assert_eq!(
        f.state.create(&f.root.issuer_token, "a", b"x"),
        Err(Error::InvalidUserToken)
    );
    assert_eq!(
        f.state
            .issue_credential(&f.root.id, &f.token.user_token, &mut f.random),
        Err(Error::InvalidIssuerToken)
    );
    assert_eq!(
        f.state
            .inspect(&f.root.id, &f.token.user_token)
            .unwrap()
            .user_count,
        1
    );
    assert_eq!(f.state.startup(&mut f.random).unwrap(), None);
    assert_eq!(
        f.state.root_for_local_operator().unwrap(),
        (f.root.id.as_str(), f.root.issuer_token.as_str())
    );
}

#[test]
fn create_modify_delete_are_independent_and_reads_public() {
    let mut f = Fixture::new();
    let (_, c) = f.root_child("feedback.*", &[Operation::Create], 10_000, 4);
    let m = f.state.create(&c.user_token, "feedback.a", b"abc").unwrap();
    assert_eq!(f.state.get("feedback.a").unwrap(), &m);
    assert_eq!(
        f.state.create(&c.user_token, "feedback.a", b"overwrite"),
        Err(Error::ObjectExists)
    );
    assert_eq!(
        f.state.create(&c.user_token, "other.a", b"x"),
        Err(Error::OutsideScope)
    );
    assert_eq!(
        f.state.modify(&c.user_token, "feedback.a", None, b"x"),
        Err(Error::ForbiddenOperation)
    );
    assert_eq!(
        f.state.delete(&c.user_token, "feedback.a", None),
        Err(Error::ForbiddenOperation)
    );
    assert_eq!(
        f.state.list(&c.user_token, "feedback.*", 1, None),
        Err(Error::ForbiddenOperation)
    );
    let (_, w) = f.root_child("feedback.*", &[Operation::Modify], 10_000, 4);
    assert_eq!(
        f.state
            .modify(&w.user_token, "feedback.missing", None, b"x"),
        Err(Error::ObjectMissing)
    );
    assert_eq!(
        f.state.create(&w.user_token, "feedback.missing", b"x"),
        Err(Error::ForbiddenOperation)
    );
    let next = f
        .state
        .modify(&w.user_token, "feedback.a", Some(&m.sha256), b"new")
        .unwrap();
    assert_eq!(
        f.state
            .modify(&w.user_token, "feedback.a", Some(&m.sha256), b"stale"),
        Err(Error::ContentMismatch)
    );
    assert_eq!(f.state.get("feedback.a").unwrap(), &next);
    let (_, d) = f.root_child("feedback.a", &[Operation::Delete], 2048, 1);
    assert_eq!(
        f.state.delete(&d.user_token, "feedback.a", Some(&m.sha256)),
        Err(Error::ContentMismatch)
    );
    f.state
        .delete(&d.user_token, "feedback.a", Some(&next.sha256))
        .unwrap();
    assert_eq!(f.state.get("feedback.a"), Err(Error::ObjectMissing));
}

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

#[test]
fn object_quota_counts_replacement_not_sum_and_delete_can_reduce_overage() {
    let mut f = Fixture::new();
    let (g, t) = f.root_child("x.*", &Operation::ALL, 2048 + 512 + 4, 1);
    let m = f.state.create(&t.user_token, "x.a", b"1234").unwrap();
    assert_eq!(
        f.state.inspect(&g.id, &t.user_token).unwrap().usage,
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
    assert_eq!(
        f.state.inspect(&g.id, &t.user_token).unwrap().usage.bytes,
        2562
    );
    f.state
        .modify(&f.token.user_token, "x.a", None, b"much larger")
        .unwrap();
    assert!(f.state.inspect(&g.id, &t.user_token).unwrap().usage.bytes > 2564);
    assert_eq!(
        f.state
            .modify(&t.user_token, "x.a", Some(&smaller.sha256), b""),
        Err(Error::ContentMismatch)
    );
    f.state.delete(&t.user_token, "x.a", None).unwrap();
    assert_eq!(
        f.state.inspect(&g.id, &t.user_token).unwrap().usage,
        Usage {
            bytes: 2048,
            objects: 0
        }
    );
}

#[test]
fn ancestor_quota_and_overlapping_independent_grants() {
    let mut f = Fixture::new();
    let (p, pt) = f.root_child("x.*", &Operation::ALL, 2048 * 2 + 512 + 1, 1);
    let (c, ct) = f.child(&pt.user_token, "x.*", &Operation::ALL, 100_000, 100);
    let (overlap, ot) = f.root_child("x.*", &Operation::ALL, 2048, 1);
    f.state.create(&ct.user_token, "x.a", b"x").unwrap();
    assert_eq!(
        f.state.inspect(&p.id, &pt.user_token).unwrap().usage,
        Usage {
            bytes: 4609,
            objects: 1
        }
    );
    assert_eq!(
        f.state.inspect(&c.id, &ct.user_token).unwrap().usage,
        Usage {
            bytes: 2561,
            objects: 1
        }
    );
    assert_eq!(
        f.state.inspect(&overlap.id, &ot.user_token).unwrap().usage,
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
    assert_eq!(
        f.state
            .inspect(&p.id, &pt.user_token)
            .unwrap()
            .usage
            .objects,
        2
    );
    f.state.delete(&ct.user_token, "x.b", None).unwrap();
    assert_eq!(
        f.state
            .inspect(&p.id, &pt.user_token)
            .unwrap()
            .usage
            .objects,
        1
    );
}

#[test]
fn quota_charges_descendant_metadata_and_extra_credentials() {
    let mut f = Fixture::new();
    let (p, pt) = f.root_child("x.*", &Operation::ALL, 2048 * 2 + 128, 100);
    let (c, ct) = f.child(&pt.user_token, "x.*", &Operation::ALL, 100_000, 100);
    assert_eq!(
        f.state.inspect(&p.id, &pt.user_token).unwrap().usage.bytes,
        4096
    );
    let second = f
        .state
        .issue_credential(&c.id, &c.issuer_token, &mut f.random)
        .unwrap();
    assert_eq!(
        f.state.inspect(&p.id, &pt.user_token).unwrap().usage.bytes,
        4224
    );
    assert_eq!(
        f.state
            .issue_credential(&c.id, &c.issuer_token, &mut f.random),
        Err(Error::QuotaExceeded)
    );
    f.state
        .revoke_credential(&c.id, &c.issuer_token, &second.user_id)
        .unwrap();
    assert_eq!(
        f.state.inspect(&c.id, &second.user_token),
        Err(Error::InvalidUserToken)
    );
    assert_eq!(
        f.state.inspect(&c.id, &ct.user_token).unwrap().user_count,
        1
    );
    assert_eq!(
        f.state.inspect(&p.id, &pt.user_token).unwrap().usage.bytes,
        4096
    );
}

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
        f.state.inspect(&p.id, &pt.user_token).unwrap().usage,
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
        f.state.inspect(&p.id, &pt.user_token).unwrap().usage,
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

#[test]
fn root_revocation_invalidates_subtree_but_never_objects_or_regenerates_on_request() {
    let mut f = Fixture::new();
    let (_, child) = f.root_child("x.*", &Operation::ALL, 100_000, 100);
    f.state
        .create(&child.user_token, "x.a", b"retained")
        .unwrap();
    f.state
        .sponsor_subscription(&child.user_token, "x.a", "s1")
        .unwrap();
    assert_eq!(
        f.state
            .revoke_grant(&f.root.id, &f.root.issuer_token)
            .unwrap(),
        vec!["s1"]
    );
    assert_eq!(
        f.state.create(&child.user_token, "x.b", b"x"),
        Err(Error::InvalidUserToken)
    );
    assert_eq!(
        f.state.create(&f.token.user_token, "x.b", b"x"),
        Err(Error::InvalidUserToken)
    );
    assert_eq!(f.state.get("x.a").unwrap().sha256, digest(b"retained"));
    assert!(f.state.root_for_local_operator().is_none());
    let new = f.state.startup(&mut f.random).unwrap().unwrap();
    assert_ne!(new.id, f.root.id);
    assert_ne!(new.issuer_token, f.root.issuer_token);
    assert_eq!(f.state.get("x.a").unwrap().sha256, digest(b"retained"));
}

#[test]
fn private_state_roundtrip_and_reject_orphan_or_invalid_metadata() {
    let mut f = Fixture::new();
    let (g, t) = f.root_child("x.*", &Operation::ALL, 100_000, 100);
    f.state.create(&t.user_token, "x.a", b"data").unwrap();
    let raw = serde_json::to_value(&f.state).unwrap();
    let restored: State = serde_json::from_value(raw.clone()).unwrap();
    restored.validate().unwrap();
    assert_eq!(
        restored.inspect(&g.id, &t.user_token),
        f.state.inspect(&g.id, &t.user_token)
    );
    let public = serde_json::to_string(&restored.inspect(&g.id, &t.user_token).unwrap()).unwrap();
    assert!(!public.contains(&g.issuer_token) && !public.contains(&t.user_token));
    let mut broken = raw.clone();
    broken["grants"][&g.id]["parent"] = serde_json::json!("nonexistent");
    let invalid: State = serde_json::from_value(broken).unwrap();
    assert_eq!(invalid.validate(), Err(Error::InvalidState));
    let mut broken = raw;
    broken["objects"]["x.a"]["sha256"] = serde_json::json!("invalid");
    let invalid: State = serde_json::from_value(broken).unwrap();
    assert_eq!(invalid.validate(), Err(Error::InvalidState));
}

#[test]
fn hierarchical_paths_are_public_objects_and_directories_are_not() {
    let mut f = Fixture::new();
    let (g, t) = f.root_child("apps/theorem-lab/*", &Operation::ALL, 100_000, 10);
    let token = &t.user_token;
    f.state
        .create(token, "apps/theorem-lab/index.html", b"html")
        .unwrap();
    f.state
        .create(token, "apps/theorem-lab/assets/main.js", b"js")
        .unwrap();
    assert_eq!(
        f.state
            .list(token, "apps/theorem-lab/*", 10, None)
            .unwrap()
            .keys,
        vec![
            "apps/theorem-lab/assets/main.js",
            "apps/theorem-lab/index.html"
        ]
    );
    assert_eq!(
        f.state.inspect(&g.id, token).unwrap().usage,
        Usage {
            bytes: 2048 + 1024 + 6,
            objects: 2
        }
    );
    assert_eq!(
        f.state
            .create(token, "apps/theorem-lab/index.html/child", b"x"),
        Err(Error::PathConflict)
    );
    assert_eq!(
        f.state.create(token, "apps/theorem-lab/assets", b"x"),
        Err(Error::PathConflict)
    );
    f.state
        .delete(token, "apps/theorem-lab/assets/main.js", None)
        .unwrap();
    assert_eq!(
        f.state.create(token, "apps/theorem-lab/assets", b"x"),
        Err(Error::PathConflict)
    );
    f.state.validate().unwrap();
}

#[test]
fn positive_child_limits_do_not_reserve_or_waive_capacity() {
    let mut f = Fixture::new();
    let token = f.token.user_token.clone();
    let spec = |bytes, objects| GrantSpec {
        locations: "x.*".into(),
        operations: Operation::ALL.to_vec(),
        max_bytes: bytes,
        max_objects: objects,
    };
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
    let (g, t) = f.root_child("x.*", &Operation::ALL, 1, 1);
    let view = f.state.inspect(&g.id, &t.user_token).unwrap();
    assert_eq!(view.max_bytes, Some(1));
    assert_eq!(view.usage.bytes, 2048);
    assert_eq!(
        f.state.create(&t.user_token, "x.a", b""),
        Err(Error::QuotaExceeded)
    );
    assert_eq!(
        f.state
            .issue_credential(&g.id, &g.issuer_token, &mut f.random),
        Err(Error::QuotaExceeded)
    );
    assert_eq!(
        f.state
            .create_grant(&t.user_token, spec(1, 1), &mut f.random),
        Err(Error::QuotaExceeded)
    );
    f.state.create(&token, "x.a", b"data").unwrap();
    assert_eq!(
        f.state.list(&t.user_token, "x.*", 1, None).unwrap().keys,
        vec!["x.a"]
    );
    assert_eq!(
        f.state.modify(&t.user_token, "x.a", None, b""),
        Err(Error::QuotaExceeded)
    );
    f.state.delete(&t.user_token, "x.a", None).unwrap();
    assert_eq!(
        f.state.inspect(&g.id, &t.user_token).unwrap().usage.bytes,
        2048
    );
    f.state.validate().unwrap();
}

#[test]
fn kawun_exact_key_child_quota_covers_full_object_plus_overhead() {
    // Mirrors the Kawun create path: a delegate-capable parent scoped to the
    // app namespace mints an exact-key child with a finite byte allowance,
    // one credential is issued, and a full 1 MiB object is created and
    // replaced through the child credential only. Usage is inclusive of the
    // grant itself: every object charges its bytes plus 512 overhead, and
    // every grant charges 2048 for itself and for each descendant grant.
    const MAX: u64 = 1024 * 1024;
    const ALLOWANCE: u64 = MAX + 512 + 2048;
    // The parent additionally carries its own 2048 descendant metadata.
    const PARENT_ALLOWANCE: u64 = MAX + 512 + 2048 + 2048;
    let mut f = Fixture::new();
    let key = format!("kawun/{}", "ab".repeat(32));
    let ops = [Operation::Create, Operation::Modify, Operation::Delete];
    let mut parent_ops = ops.to_vec();
    parent_ops.push(Operation::Delegate);
    let (parent, parent_token) = f.child(
        &f.token.user_token.clone(),
        "kawun/*",
        &parent_ops,
        PARENT_ALLOWANCE,
        10,
    );
    assert_eq!(parent.locations, "kawun/*");
    let (child, cred) = f.child(&parent_token.user_token, &key, &ops, ALLOWANCE, 1);
    assert_eq!(child.locations, key);
    assert_eq!(child.operations, ops);
    let body = vec![0x61; MAX as usize];
    let meta = f.state.create(&cred.user_token, &key, &body).unwrap();
    assert_eq!(meta.bytes, MAX);
    let again = vec![0x62; MAX as usize];
    f.state
        .modify(&cred.user_token, &key, Some(&meta.sha256), &again)
        .unwrap();
    // One byte short of the allowance rejects a full-size create. The
    // tight child lives under a roomy parent so only its own quota binds.
    let key2 = format!("kawun/{}", "cd".repeat(32));
    let (_roomy, roomy_token) = f.child(
        &f.token.user_token.clone(),
        "kawun/*",
        &parent_ops,
        ALLOWANCE * 4,
        10,
    );
    let (_tight, tight_cred) = f.child(&roomy_token.user_token, &key2, &ops, ALLOWANCE - 1, 1);
    assert_eq!(
        f.state.create(&tight_cred.user_token, &key2, &body),
        Err(Error::QuotaExceeded)
    );
    // The parent already carries this child's 2048 metadata, so a second
    // child no longer fits: the parent consumes all descendant metadata.
    assert_eq!(
        f.state.create_grant(
            &parent_token.user_token,
            GrantSpec {
                locations: key2.clone(),
                operations: ops.to_vec(),
                max_bytes: ALLOWANCE,
                max_objects: 1,
            },
            &mut f.random,
        ),
        Err(Error::QuotaExceeded)
    );
    f.state.validate().unwrap();
}

#[test]
fn persisted_state_requires_the_directory_index() {
    let mut raw = serde_json::to_value(State::default()).unwrap();
    raw.as_object_mut().unwrap().remove("directories");
    assert!(serde_json::from_value::<State>(raw).is_err());
}
