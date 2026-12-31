use skrynia_grant_database::{Error, Executor, Metadata, ObjectVersion};
use skrynia_grant_model::{
    self as model, GrantSpec, IssuedCredential, IssuedGrant, Operation, Random, State, digest,
};
use skrynia_sqlite_provider::{Batch, Cell, Database, Mode, Reply, Statement};
use std::sync::{Arc, Barrier};
use std::thread;

#[derive(Clone)]
struct Entropy(u64);
impl Random for Entropy {
    fn fill(&mut self, bytes: &mut [u8]) -> model::Result<()> {
        for b in bytes {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *b = (self.0 >> 32) as u8;
        }
        Ok(())
    }
}
fn version(m: &Metadata<Database>, data: &[u8]) -> ObjectVersion {
    let version = m.reserve_version(0).unwrap();
    m.reserve_upload_bytes(&version, 0, data.len() as u64)
        .unwrap();
    ObjectVersion {
        bytes: data.len() as u64,
        sha256: digest(data),
        version,
    }
}
fn spec(locations: &str, max_bytes: u64, max_objects: u64) -> GrantSpec {
    GrantSpec {
        locations: locations.into(),
        operations: Operation::ALL.to_vec(),
        max_bytes,
        max_objects,
    }
}
struct Fixture {
    _dir: tempfile::TempDir,
    db: Database,
    metadata: Metadata<Database>,
    root: IssuedGrant,
    user: IssuedCredential,
    random: Entropy,
}
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::initialize(&dir.path().join("grant.db")).unwrap();
    let metadata = Metadata::new(db.clone());
    metadata.initialize().unwrap();
    let mut random = Entropy(42);
    let root = metadata.startup(&mut random).unwrap().unwrap();
    let user = metadata
        .issue(&root.id, &root.issuer_token, &mut random)
        .unwrap();
    Fixture {
        _dir: dir,
        db,
        metadata,
        root,
        user,
        random,
    }
}
fn raw(db: &Database, sqls: &[&str], mode: Mode) -> Vec<skrynia_sqlite_provider::Rows> {
    let reply = db
        .execute(
            &Batch {
                mode,
                statements: sqls
                    .iter()
                    .map(|s| Statement {
                        sql: (*s).into(),
                        params: vec![],
                        expect_changes: None,
                        expect_rows: None,
                    })
                    .collect(),
            },
            1024 * 1024,
        )
        .unwrap();
    match reply {
        Reply::Committed { results } => results,
        _ => panic!("{reply:?}"),
    }
}
#[test]
fn matches_model_across_authority_and_overlapping_scopes() {
    let mut f = fixture();
    let mut state = State::default();
    let mut random = Entropy(42);
    let root = state.startup(&mut random).unwrap().unwrap();
    assert_eq!(root, f.root);
    let user = state
        .issue_credential(&root.id, &root.issuer_token, &mut random)
        .unwrap();
    assert_eq!(user, f.user);
    let m = &f.metadata;
    let mut grants = vec![(root.id.clone(), user.user_token.clone())];
    for locations in [
        "antonina/*",
        "antonina/issue*",
        "antonina/issue_1",
        "antonina/Issue*",
        "",
    ] {
        let g = state
            .create_grant(&user.user_token, spec(locations, 20_000, 20), &mut random)
            .unwrap();
        let actual = m
            .delegate(&user.user_token, spec(locations, 20_000, 20), &mut f.random)
            .unwrap();
        assert_eq!(g, actual);
        let u = state
            .issue_credential(&g.id, &g.issuer_token, &mut random)
            .unwrap();
        let actual = m.issue(&g.id, &g.issuer_token, &mut f.random).unwrap();
        assert_eq!(u, actual);
        grants.push((g.id, u.user_token));
    }
    let check = |state: &State| {
        for (id, token) in &grants {
            assert_eq!(
                m.inspect(id, token).unwrap(),
                state.inspect(id, token).unwrap()
            );
        }
        assert_eq!(
            m.list(&user.user_token, "*", 100, None).unwrap(),
            state.list(&user.user_token, "*", 100, None).unwrap()
        );
    };
    check(&state);
    for (i, key) in [
        "antonina/issue_1",
        "antonina/issue_2",
        "antonina/Issue_1",
        "other/key",
    ]
    .iter()
    .enumerate()
    {
        let value = format!("value {i}");
        state
            .create(&user.user_token, key, value.as_bytes())
            .unwrap();
        m.create(&user.user_token, key, &version(m, value.as_bytes()))
            .unwrap();
        check(&state);
    }
    let key = "antonina/issue_1";
    let current = m.head(key).unwrap();
    assert_eq!(
        m.modify(
            &user.user_token,
            key,
            Some(&"f".repeat(64)),
            &version(m, b"new")
        ),
        Err(Error::Denied(model::Error::ContentMismatch))
    );
    state
        .modify(&user.user_token, key, Some(&current.sha256), b"new")
        .unwrap();
    m.modify(
        &user.user_token,
        key,
        Some(&current.sha256),
        &version(m, b"new"),
    )
    .unwrap();
    check(&state);
    state.delete(&user.user_token, key, None).unwrap();
    m.delete(&user.user_token, key, None).unwrap();
    check(&state);
    assert_eq!(
        m.create(&user.user_token, "antonina", &version(m, b"x")),
        Err(Error::Denied(model::Error::PathConflict))
    );
    // A grant created after objects exist receives correct indexed usage.
    let g = state
        .create_grant(&user.user_token, spec("antonina/*", 1, 1), &mut random)
        .unwrap();
    let actual = m
        .delegate(&user.user_token, spec("antonina/*", 1, 1), &mut f.random)
        .unwrap();
    assert_eq!(g, actual);
    let u = state
        .issue_credential(&g.id, &g.issuer_token, &mut random)
        .unwrap();
    let actual = m.issue(&g.id, &g.issuer_token, &mut f.random).unwrap();
    assert_eq!(u, actual);
    assert_eq!(
        m.inspect(&g.id, &u.user_token).unwrap(),
        state.inspect(&g.id, &u.user_token).unwrap()
    );
    assert_eq!(
        m.create(&u.user_token, "antonina/new", &version(m, b"x")),
        Err(Error::Denied(model::Error::QuotaExceeded))
    );
    state.revoke_grant(&g.id, &g.issuer_token).unwrap();
    m.revoke_grant(&g.id, &g.issuer_token).unwrap();
    check(&state);
}

#[test]
fn shared_quota_is_atomic_under_sixteen_writers() {
    let mut f = fixture();
    let g = f
        .metadata
        .delegate(
            &f.user.user_token,
            spec("board/*", 1_000_000, 4),
            &mut f.random,
        )
        .unwrap();
    let u = f
        .metadata
        .issue(&g.id, &g.issuer_token, &mut f.random)
        .unwrap();
    let start = Arc::new(Barrier::new(16));
    let handles: Vec<_> = (0..16)
        .map(|i| {
            let db = f.db.clone();
            let start = start.clone();
            let token = u.user_token.clone();
            thread::spawn(move || {
                start.wait();
                {
                    let m = Metadata::new(db);
                    m.create(&token, &format!("board/{i}"), &version(&m, b"x"))
                }
            })
        })
        .collect();
    let mut successes = 0;
    for h in handles {
        match h.join().unwrap() {
            Ok(()) => successes += 1,
            Err(Error::Denied(model::Error::QuotaExceeded)) => (),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(successes, 4);
    let usage = f.metadata.inspect(&g.id, &u.user_token).unwrap().usage;
    assert_eq!(usage.objects, 4);
    assert_eq!(usage.bytes, 2048 + 4 * 513);
}

#[test]
fn concurrent_cas_has_one_winner_and_one_retired_version() {
    let f = fixture();
    f.metadata
        .create(
            &f.user.user_token,
            "board/pointer",
            &version(&f.metadata, b"before"),
        )
        .unwrap();
    let previous = digest(b"before");
    let barrier = Arc::new(Barrier::new(8));
    let handles: Vec<_> = (0..8)
        .map(|i| {
            let db = f.db.clone();
            let token = f.user.user_token.clone();
            let prev = previous.clone();
            let start = barrier.clone();
            thread::spawn(move || {
                start.wait();
                let m = Metadata::new(db);
                m.modify(
                    &token,
                    "board/pointer",
                    Some(&prev),
                    &version(&m, &[i as u8]),
                )
            })
        })
        .collect();
    let mut wins = 0;
    for h in handles {
        match h.join().unwrap() {
            Ok(()) => wins += 1,
            Err(Error::Denied(model::Error::ContentMismatch)) => (),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(wins, 1);
    let rows = raw(
        &f.db,
        &["SELECT count(*) FROM retired_versions"],
        Mode::Read,
    );
    assert!(matches!(rows[0].rows[0][0], Cell::Integer(1)));
}

#[test]
fn outbox_failure_rolls_back_objects_directories_and_quota() {
    let f = fixture();
    // Synthetic subscription fixture; lifecycle and sender integration are
    // separate from this object's atomic metadata/enqueue path.
    raw(
        &f.db,
        &[
            &format!(
                "INSERT INTO subscriptions VALUES('s','{}','board/*',7,'https://example.invalid/p','p','a','h')",
                f.root.id
            ),
            "UPDATE push_config SET max_outbox=0",
        ],
        Mode::Write,
    );
    let before = f.metadata.inspect(&f.root.id, &f.user.user_token).unwrap();
    assert_eq!(
        f.metadata
            .create(&f.user.user_token, "board/key", &version(&f.metadata, b"x")),
        Err(Error::OutboxFull)
    );
    assert_eq!(
        f.metadata.head("board/key"),
        Err(Error::Denied(model::Error::ObjectMissing))
    );
    assert_eq!(
        f.metadata.inspect(&f.root.id, &f.user.user_token).unwrap(),
        before
    );
    let rows = raw(&f.db, &["SELECT count(*) FROM directories"], Mode::Read);
    assert!(matches!(rows[0].rows[0][0], Cell::Integer(0)));
    raw(&f.db, &["UPDATE push_config SET max_outbox=1"], Mode::Write);
    f.metadata
        .create(&f.user.user_token, "board/key", &version(&f.metadata, b"x"))
        .unwrap();
    raw(
        &f.db,
        &["UPDATE outbox SET attempts=3,next_at=100"],
        Mode::Write,
    );
    f.metadata
        .modify(
            &f.user.user_token,
            "board/key",
            None,
            &version(&f.metadata, b"y"),
        )
        .unwrap();
    let rows = raw(
        &f.db,
        &["SELECT generation,attempts,next_at FROM outbox"],
        Mode::Read,
    );
    assert!(matches!(
        rows[0].rows[0].as_slice(),
        [Cell::Integer(2), Cell::Integer(3), Cell::Integer(100)]
    ));
    f.metadata
        .revoke_grant(&f.root.id, &f.root.issuer_token)
        .unwrap();
    assert!(f.metadata.head("board/key").is_ok());
    assert_eq!(
        f.metadata.delete(&f.user.user_token, "board/key", None),
        Err(Error::Denied(model::Error::InvalidUserToken))
    );
}

#[test]
fn subscription_lifecycle_and_stale_receipts() {
    use skrynia_grant_push::{Keys, Outcome, PushConfig, Receipt, record_hash};
    let mut f = fixture();
    f.metadata
        .startup_push(PushConfig::default(), &mut f.random)
        .unwrap();
    let vapid = f.metadata.local_vapid().unwrap();
    assert!(vapid.validate());
    assert_eq!(vapid.public_key, f.metadata.vapid().unwrap());
    let keys = Keys {
        p256dh: vapid.public_key,
        auth: "AAAAAAAAAAAAAAAAAAAAAA".into(),
    };
    let g = f
        .metadata
        .delegate(
            &f.user.user_token,
            spec("board/*", 100_000, 10),
            &mut f.random,
        )
        .unwrap();
    let u = f
        .metadata
        .issue(&g.id, &g.issuer_token, &mut f.random)
        .unwrap();
    let s = f
        .metadata
        .subscribe(
            Some(&u.user_token),
            "board/*",
            None,
            "https://example.com/push",
            keys.clone(),
            None,
            &mut f.random,
        )
        .unwrap();
    assert!(!s.deduped);
    assert_eq!(
        f.metadata
            .inspect(&g.id, &u.user_token)
            .unwrap()
            .usage
            .bytes,
        2048 + 4096
    );
    assert!(matches!(
        f.metadata.subscribe(
            Some(&u.user_token),
            "board/*",
            None,
            "https://example.com/push",
            keys.clone(),
            None,
            &mut f.random
        ),
        Err(Error::Push("capability_required"))
    ));
    f.metadata
        .create(&u.user_token, "board/one", &version(&f.metadata, b"x"))
        .unwrap();
    let first = f.metadata.due(0, 100).unwrap().pop().unwrap();
    let stale = Receipt {
        id: s.id.clone(),
        generation: first.pending.generation,
        outcome: Outcome::Ack,
        attempts: 0,
        next_at: 0,
        record_hash: record_hash(&first.subscription),
    };
    let refreshed = f
        .metadata
        .subscribe(
            None,
            "board/*",
            Some(vec!["delete".into(), "create".into(), "replace".into()]),
            "https://example.com/push",
            keys,
            Some(&s.capability),
            &mut f.random,
        )
        .unwrap();
    assert!(refreshed.deduped);
    assert_eq!(refreshed.id, s.id);
    assert!(!f.metadata.apply_receipt(&stale).unwrap());
    assert_eq!(
        f.metadata.unsubscribe(&s.id, &s.capability),
        Err(Error::Push("invalid_capability"))
    );
    let current = f.metadata.due(0, 100).unwrap().pop().unwrap();
    let retry = Receipt {
        id: s.id.clone(),
        generation: current.pending.generation,
        outcome: Outcome::Retry,
        attempts: 1,
        next_at: 50,
        record_hash: record_hash(&current.subscription),
    };
    assert!(f.metadata.apply_receipt(&retry).unwrap());
    assert!(!f.metadata.apply_receipt(&retry).unwrap());
    assert!(f.metadata.due(49, 100).unwrap().is_empty());
    assert_eq!(f.metadata.due(50, 100).unwrap().len(), 1);
    f.metadata
        .modify(
            &u.user_token,
            "board/one",
            None,
            &version(&f.metadata, b"y"),
        )
        .unwrap();
    assert!(!f.metadata.apply_receipt(&retry).unwrap());
    let current = f.metadata.due(50, 100).unwrap().pop().unwrap();
    let retire = Receipt {
        id: s.id.clone(),
        generation: current.pending.generation,
        outcome: Outcome::Retire,
        attempts: 1,
        next_at: 0,
        record_hash: record_hash(&current.subscription),
    };
    assert!(f.metadata.apply_receipt(&retire).unwrap());
    assert!(f.metadata.due(100, 100).unwrap().is_empty());
    assert_eq!(
        f.metadata
            .inspect(&g.id, &u.user_token)
            .unwrap()
            .usage
            .bytes,
        2048 + 513
    );
}

#[test]
fn nested_grants_and_extra_credentials_match_model() {
    let mut f = fixture();
    let mut state = State::default();
    let mut random = Entropy(42);
    let root = state.startup(&mut random).unwrap().unwrap();
    let user = state
        .issue_credential(&root.id, &root.issuer_token, &mut random)
        .unwrap();
    let mut parent = user.user_token.clone();
    let mut roster = vec![(root.id, user.user_token)];
    let mut child = None;
    for scope in ["app*", "app/*", "app/key"] {
        let grant = state
            .create_grant(&parent, spec(scope, 100_000, 10), &mut random)
            .unwrap();
        assert_eq!(
            f.metadata
                .delegate(&parent, spec(scope, 100_000, 10), &mut f.random)
                .unwrap(),
            grant
        );
        let first = state
            .issue_credential(&grant.id, &grant.issuer_token, &mut random)
            .unwrap();
        assert_eq!(
            f.metadata
                .issue(&grant.id, &grant.issuer_token, &mut f.random)
                .unwrap(),
            first
        );
        let second = state
            .issue_credential(&grant.id, &grant.issuer_token, &mut random)
            .unwrap();
        assert_eq!(
            f.metadata
                .issue(&grant.id, &grant.issuer_token, &mut f.random)
                .unwrap(),
            second
        );
        for (id, token) in &roster {
            assert_eq!(
                f.metadata.inspect(id, token).unwrap(),
                state.inspect(id, token).unwrap()
            );
        }
        state
            .revoke_credential(&grant.id, &grant.issuer_token, &second.user_id)
            .unwrap();
        f.metadata
            .revoke_user(&grant.id, &grant.issuer_token, &second.user_id)
            .unwrap();
        assert_eq!(
            f.metadata.inspect(&grant.id, &first.user_token).unwrap(),
            state.inspect(&grant.id, &first.user_token).unwrap()
        );
        roster.push((grant.id.clone(), first.user_token.clone()));
        parent = first.user_token;
        if child.is_none() {
            child = Some(grant);
        }
    }
    let child = child.unwrap();
    state.revoke_grant(&child.id, &child.issuer_token).unwrap();
    f.metadata
        .revoke_grant(&child.id, &child.issuer_token)
        .unwrap();
    assert_eq!(
        f.metadata.inspect(&roster[0].0, &roster[0].1).unwrap(),
        state.inspect(&roster[0].0, &roster[0].1).unwrap()
    );
    for (id, token) in roster.iter().skip(1) {
        assert_eq!(
            f.metadata.inspect(id, token),
            Err(Error::Denied(model::Error::InvalidUserToken))
        );
    }
}

#[test]
fn upload_preflight_rejects_impossible_requests_and_does_not_reserve() {
    let mut f = fixture();
    let m = &f.metadata;
    let g = m
        .delegate(
            &f.user.user_token,
            spec("board/*", 10_000, 1),
            &mut f.random,
        )
        .unwrap();
    let u = m.issue(&g.id, &g.issuer_token, &mut f.random).unwrap();
    let token = &u.user_token;
    assert_eq!(
        m.preflight_upload("invalid", "board/a", None),
        Err(Error::Denied(model::Error::InvalidUserToken))
    );
    assert_eq!(
        m.preflight_upload(token, "other/a", None),
        Err(Error::Denied(model::Error::OutsideScope))
    );
    assert_eq!(
        m.preflight_upload(token, "board/missing", Some(None)),
        Err(Error::Denied(model::Error::ObjectMissing))
    );
    let before = m.inspect(&g.id, token).unwrap();
    m.preflight_upload(token, "board/a", None).unwrap();
    m.preflight_upload(token, "board/b", None).unwrap();
    assert_eq!(m.inspect(&g.id, token).unwrap(), before);
    m.create(token, "board/a", &version(m, b"old")).unwrap();
    assert_eq!(
        m.preflight_upload(token, "board/a", None),
        Err(Error::Denied(model::Error::ObjectExists))
    );
    assert_eq!(
        m.preflight_upload(token, "board/b", None),
        Err(Error::Denied(model::Error::QuotaExceeded))
    );
    assert_eq!(
        m.create(token, "board/b", &version(m, b"late")),
        Err(Error::Denied(model::Error::QuotaExceeded))
    );
    let old = digest(b"old");
    m.preflight_upload(token, "board/a", Some(Some(&old)))
        .unwrap();
    m.modify(token, "board/a", Some(&old), &version(m, b"new"))
        .unwrap();
    assert_eq!(
        m.preflight_upload(token, "board/a", Some(Some(&old))),
        Err(Error::Denied(model::Error::ContentMismatch))
    );
    assert_eq!(
        m.modify(token, "board/a", Some(&old), &version(m, b"late")),
        Err(Error::Denied(model::Error::ContentMismatch))
    );
}

#[test]
fn version_leases_fence_expired_uploads_and_never_reuse_names() {
    use skrynia_grant_database::UPLOAD_LEASE_MS;
    let f = fixture();
    let m = &f.metadata;
    let token = &f.user.user_token;
    let a = version(m, b"a");
    let b = version(m, b"b");
    assert_ne!(a.version, b.version);
    m.renew_version(&a.version, 100).unwrap();
    m.expire_versions(UPLOAD_LEASE_MS, 1).unwrap();
    assert_eq!(m.retired_versions(10).unwrap(), vec![b.version.clone()]);
    assert_eq!(
        m.renew_version(&b.version, UPLOAD_LEASE_MS),
        Err(Error::Busy)
    );
    assert_eq!(m.create(token, "board/b", &b), Err(Error::Busy));
    assert!(!m.is_orphan_version(&b.version).unwrap());
    m.acknowledge_retired(&b.version).unwrap();
    assert!(m.is_orphan_version(&b.version).unwrap());
    assert_eq!(m.create(token, "board/b", &b), Err(Error::Busy));
    m.create(token, "board/a", &a).unwrap();
    assert!(!m.is_orphan_version(&a.version).unwrap());
    m.abandon_version(&a.version).unwrap();
    assert!(m.retired_versions(10).unwrap().is_empty());
    let c = version(m, b"c");
    assert_ne!(c.version, b.version);
    m.modify(token, "board/a", None, &c).unwrap();
    assert_eq!(m.retired_versions(10).unwrap(), vec![a.version.clone()]);
    m.acknowledge_retired(&a.version).unwrap();
    assert!(m.is_orphan_version(&a.version).unwrap());
    assert!(!m.is_orphan_version(&c.version).unwrap());
    assert!(!m.is_orphan_version("unrelated").unwrap());
    let foreign = format!("{}{}", "f".repeat(16), &a.version[16..]);
    assert!(!m.is_orphan_version(&foreign).unwrap());
    let d = version(m, b"d");
    m.abandon_version(&d.version).unwrap();
    m.abandon_version(&d.version).unwrap();
    assert_eq!(m.retired_versions(10).unwrap(), vec![d.version.clone()]);
    m.acknowledge_retired(&d.version).unwrap();
    m.acknowledge_retired(&d.version).unwrap();
    assert!(m.is_orphan_version(&d.version).unwrap());
}

#[test]
fn expiry_and_commit_have_one_serialized_outcome() {
    use skrynia_grant_database::UPLOAD_LEASE_MS;
    let f = fixture();
    let m = &f.metadata;
    let v = version(m, b"x");
    let token = f.user.user_token.clone();
    let db = f.db.clone();
    let v2 = v.clone();
    let start = Arc::new(Barrier::new(2));
    let other = start.clone();
    let writer = thread::spawn(move || {
        other.wait();
        Metadata::new(db).create(&token, "board/a", &v2)
    });
    start.wait();
    m.expire_versions(UPLOAD_LEASE_MS, 1).unwrap();
    match writer.join().unwrap() {
        Ok(()) => {
            assert_eq!(m.head("board/a").unwrap(), v);
            assert!(m.retired_versions(10).unwrap().is_empty());
        }
        Err(Error::Busy) => {
            assert_eq!(
                m.head("board/a"),
                Err(Error::Denied(model::Error::ObjectMissing))
            );
            assert_eq!(m.retired_versions(10).unwrap(), vec![v.version]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn collector_reclaims_bounded_work_and_preserves_open_and_live_files() {
    use skrynia_grant_database::{UPLOAD_LEASE_MS, reclaim::Reclaimer};
    use std::{fs, io::Read};
    let f = fixture();
    let m = &f.metadata;
    let token = &f.user.user_token;
    let dir = f._dir.path().join("versions");
    fs::create_dir(&dir).unwrap();
    let first = version(m, b"first");
    fs::write(dir.join(&first.version), b"first").unwrap();
    m.create(token, "board/a", &first).unwrap();
    let mut old_reader = fs::File::open(dir.join(&first.version)).unwrap();
    let current = version(m, b"current");
    fs::write(dir.join(&current.version), b"current").unwrap();
    m.modify(token, "board/a", None, &current).unwrap();
    let expired = version(m, b"expired");
    fs::write(dir.join(&expired.version), b"expired").unwrap();
    let abandoned = version(m, b"abandoned");
    fs::write(dir.join(&abandoned.version), b"abandoned").unwrap();
    m.abandon_version(&abandoned.version).unwrap();
    let late = version(m, b"late");
    m.abandon_version(&late.version).unwrap();
    m.acknowledge_retired(&late.version).unwrap(); // collector previously saw no file
    fs::write(dir.join(&late.version), b"late").unwrap();
    let fresh = m.reserve_version(UPLOAD_LEASE_MS).unwrap();
    fs::write(dir.join(&fresh), b"active upload").unwrap();
    fs::write(dir.join("not-a-version"), b"unrelated").unwrap();
    let foreign = format!("{}{}", "f".repeat(16), &first.version[16..]);
    fs::write(dir.join(&foreign), b"foreign").unwrap();
    let future = format!("{}7fffffffffffffff", &first.version[..16]);
    fs::write(dir.join(&future), b"unallocated").unwrap();
    let mut collector = Reclaimer::new(Metadata::new(f.db.clone()), dir.clone()).unwrap();
    let mut retired = 0;
    let mut orphans = 0;
    for _ in 0..20 {
        let report = collector.tick(UPLOAD_LEASE_MS, 2).unwrap();
        assert!(report.retired <= 2 && report.scanned <= 2 && report.orphans <= 2);
        retired += report.retired;
        orphans += report.orphans;
    }
    assert_eq!(retired, 3);
    assert_eq!(orphans, 1);
    assert!(m.retired_versions(10).unwrap().is_empty());
    for v in [first, expired, abandoned, late] {
        assert!(!dir.join(&v.version).exists());
    }
    let mut bytes = Vec::new();
    old_reader.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"first");
    assert_eq!(fs::read(dir.join(&current.version)).unwrap(), b"current");
    assert_eq!(fs::read(dir.join(&fresh)).unwrap(), b"active upload");
    assert_eq!(fs::read(dir.join("not-a-version")).unwrap(), b"unrelated");
    assert_eq!(fs::read(dir.join(&foreign)).unwrap(), b"foreign");
    assert_eq!(fs::read(dir.join(&future)).unwrap(), b"unallocated");
    assert_eq!(m.head("board/a").unwrap(), current);
}

#[cfg(unix)]
#[test]
fn collector_refuses_nonregular_retired_path_without_acknowledging_it() {
    use skrynia_grant_database::reclaim::Reclaimer;
    use std::{fs, os::unix::fs::symlink};
    let f = fixture();
    let m = &f.metadata;
    let v = version(m, b"x");
    m.abandon_version(&v.version).unwrap();
    let dir = f._dir.path().join("versions");
    fs::create_dir(&dir).unwrap();
    let target = f._dir.path().join("outside");
    fs::write(&target, b"must survive").unwrap();
    symlink(&target, dir.join(&v.version)).unwrap();
    let mut collector = Reclaimer::new(Metadata::new(f.db.clone()), dir).unwrap();
    assert!(collector.tick(0, 10).is_err());
    assert_eq!(fs::read(target).unwrap(), b"must survive");
    assert_eq!(m.retired_versions(10).unwrap(), vec![v.version]);
}

#[test]
fn staging_budget_bounds_concurrent_reservations_and_holds_abandoned_charge() {
    let f = fixture();
    let m = &f.metadata;
    m.configure_staging(100, 2).unwrap();
    let a = m.reserve_version(0).unwrap();
    let b = m.reserve_version(0).unwrap();
    assert_eq!(m.reserve_version(0), Err(Error::Busy));
    let start = Arc::new(Barrier::new(2));
    let handles = [a.clone(), b.clone()].map(|v| {
        let db = f.db.clone();
        let start = start.clone();
        thread::spawn(move || {
            start.wait();
            (v.clone(), Metadata::new(db).reserve_upload_bytes(&v, 0, 60))
        })
    });
    let mut winner = None;
    let mut loser = None;
    for h in handles {
        let (v, r) = h.join().unwrap();
        match r {
            Ok(()) => winner = Some(v),
            Err(Error::Busy) => loser = Some(v),
            _ => panic!("{r:?}"),
        }
    }
    let winner = winner.unwrap();
    let loser = loser.unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 60);
    m.reserve_upload_bytes(&loser, 0, 40).unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 100);
    assert_eq!(m.configure_staging(99, 2), Err(Error::Busy));
    m.reserve_upload_bytes(&winner, 0, 10).unwrap(); // no shrinking
    assert_eq!(m.staging_budget().unwrap().bytes, 100);
    m.abandon_version(&winner).unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 100);
    assert_eq!(m.reserve_version(0), Err(Error::Busy));
    m.acknowledge_retired(&winner).unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 40);
    let third = m.reserve_version(0).unwrap();
    m.reserve_upload_bytes(&third, 0, 60).unwrap();
    m.expire_versions(skrynia_grant_database::UPLOAD_LEASE_MS, 10)
        .unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 100);
    assert_eq!(m.staging_budget().unwrap().uploads, 2);
    assert_eq!(m.reserve_upload_bytes(&third, 0, 60), Err(Error::Busy));
    m.acknowledge_retired_batch(&[third, loser]).unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 0);
    assert_eq!(m.staging_budget().unwrap().uploads, 0);
}

#[test]
fn commit_consumes_only_a_sufficient_reservation_and_rolls_back_charge_on_denial() {
    let mut f = fixture();
    let m = &f.metadata;
    m.configure_staging(100, 2).unwrap();
    let v = ObjectVersion {
        version: m.reserve_version(0).unwrap(),
        bytes: 3,
        sha256: digest(b"abc"),
    };
    m.reserve_upload_bytes(&v.version, 0, 2).unwrap();
    assert_eq!(
        m.create(&f.user.user_token, "board/a", &v),
        Err(Error::Busy)
    );
    assert_eq!(m.staging_budget().unwrap().bytes, 2);
    m.reserve_upload_bytes(&v.version, 0, 3).unwrap();
    let g = m
        .delegate(&f.user.user_token, spec("board/*", 2560, 1), &mut f.random)
        .unwrap();
    let u = m.issue(&g.id, &g.issuer_token, &mut f.random).unwrap();
    assert_eq!(
        m.create(&u.user_token, "board/a", &v),
        Err(Error::Denied(model::Error::QuotaExceeded))
    );
    assert_eq!(m.staging_budget().unwrap().bytes, 3);
    assert_eq!(m.staging_budget().unwrap().uploads, 1);
    m.create(&f.user.user_token, "board/a", &v).unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 0);
    assert_eq!(m.staging_budget().unwrap().uploads, 0);
    m.delete(&f.user.user_token, "board/a", None).unwrap();
    assert_eq!(m.staging_budget().unwrap().bytes, 0);
}
