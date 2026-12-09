//! Host-only tests with injected capabilities. No sockets, DNS or timers.
use crate::{
    Applied, Delivery, Fixture, GrantSenderConfig, Keys, Lock, Outcome, Pending, PushConfig,
    PushSnapshot, Receipt, ReceiptStore, Record, Sender, StateFile, Vapid, apply, backoff, deliver,
    due, due_record, opt_in, parse_fixture, parse_receipt, parse_state, receipt_name, record_hash,
    sha256_hex, valid_fixture, valid_receipt, valid_state, vapid_key, write_receipt,
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use webpush_sender::{
    error::IoFailure,
    pump::Clock,
    push::{FakeTransport, Rng},
    sub::Resolver,
};

static NEXT: AtomicU64 = AtomicU64::new(0);
fn temp(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "grant-delivery-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

struct TestRng(u8);
impl Rng for TestRng {
    fn fill(&self, out: &mut [u8]) {
        for b in out {
            *b = self.0.max(1);
        }
    }
}

struct TestClock(Cell<u64>);
impl Clock for TestClock {
    fn now_ms(&self) -> u64 {
        self.0.get()
    }
    fn sleep_ms(&self, ms: u64) {
        self.0.set(self.0.get() + ms);
    }
}

struct TestResolver(Vec<IpAddr>);
impl Resolver for TestResolver {
    fn resolve(&self, _: &str) -> Result<Vec<IpAddr>, IoFailure> {
        Ok(self.0.clone())
    }
}
fn public() -> TestResolver {
    TestResolver(vec![IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))])
}

fn keys() -> Keys {
    use base64ct::{Base64UrlUnpadded, Encoding};
    use p256::{SecretKey, elliptic_curve::sec1::ToEncodedPoint};
    let key = SecretKey::from_slice(&[7u8; 32]).unwrap();
    Keys {
        p256dh: Base64UrlUnpadded::encode_string(key.public_key().to_encoded_point(false).as_bytes()),
        auth: Base64UrlUnpadded::encode_string(&[9u8; 16]),
    }
}
fn record(id: &str) -> Record {
    Record {
        id: id.into(),
        grant_id: "b".repeat(32),
        locations: "a/*".into(),
        events: vec!["create".into()],
        endpoint: "https://push.example.com/sub".into(),
        keys: keys(),
        cap_hash: "f".repeat(64),
    }
}
fn pending(generation: u64, attempts: u32, next_at: u64) -> Pending {
    Pending {
        generation,
        attempts,
        next_at,
    }
}
fn vapid() -> Vapid {
    use base64ct::{Base64UrlUnpadded, Encoding};
    use p256::{SecretKey, elliptic_curve::sec1::ToEncodedPoint};
    let secret = SecretKey::from_slice(&[5u8; 32]).unwrap();
    Vapid {
        private_key: Base64UrlUnpadded::encode_string(&[5u8; 32]),
        public_key: Base64UrlUnpadded::encode_string(secret.public_key().to_encoded_point(false).as_bytes()),
    }
}
fn config(dir: &std::path::Path) -> GrantSenderConfig {
    GrantSenderConfig {
        push_state: dir.join("state.json"),
        receipt_dir: dir.join("receipts"),
        vapid_subject: "mailto:ops@example.invalid".into(),
        ttl_secs: 60,
        topic: [2u8; 16],
        max_attempts: 12,
        batch: 8,
    }
}
fn snapshot(generation: u64) -> PushSnapshot {
    let id = "a".repeat(32);
    PushSnapshot {
        vapid: Some(vapid()),
        config: PushConfig {
            max_subscriptions: 2000,
            max_outbox: 10000,
        },
        subscriptions: BTreeMap::from([(id.clone(), record(&id))]),
        outbox: BTreeMap::from([(id, pending(generation, 0, 0))]),
        generation,
    }
}
fn receipt(outcome: Outcome, generation: u64, attempts: u32, next_at: u64) -> Receipt {
    let r = record(&"a".repeat(32));
    Receipt {
        id: "a".repeat(32),
        generation,
        outcome,
        attempts,
        next_at,
        record_hash: record_hash(&r.endpoint, &r.keys.p256dh, &r.keys.auth, &r.cap_hash),
    }
}
fn write_state(path: &std::path::Path, generation: u64) {
    std::fs::write(
        path,
        serde_json::to_vec(&StateFile {
            push: snapshot(generation),
        })
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn testkit_runs_real_sender_over_guest_shaped_snapshot() {
    let dir = temp("testkit");
    let cfg = config(&dir);
    // Actual guest-shaped snapshot: includes opaque grants field and nested push.
    let id = "a".repeat(32);
    let state = serde_json::json!({
        "grants": {"opaque":"guest-owned"},
        "push": {
            "vapid": snapshot(1).vapid,
            "config": {"maxSubscriptions":2000,"maxOutbox":10000},
            "subscriptions": { &id: record(&id) },
            "outbox": { &id: {"generation":1,"attempts":0,"nextAt":0} },
            "generation": 1
        }
    });
    std::fs::write(&cfg.push_state, serde_json::to_vec(&state).unwrap()).unwrap();
    let before = std::fs::read(&cfg.push_state).unwrap();
    let transport = FakeTransport::new(201);
    let report = crate::testkit::run_once(&cfg, &public(), &transport, 0, 3).unwrap();
    assert_eq!((report.due, report.acked), (1, 1));
    assert_eq!(std::fs::read(&cfg.push_state).unwrap(), before);
    let receipts = crate::testkit::list_receipts(&cfg.receipt_dir).unwrap();
    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0].outcome, Outcome::Ack);
    assert_eq!(receipts[0].generation, 1);
}

#[test]
fn nested_snapshot_is_strict() {
    let snap = snapshot(1);
    assert!(valid_state(&snap));
    let bytes = serde_json::to_vec(&StateFile { push: snap.clone() }).unwrap();
    assert_eq!(parse_state(&bytes).unwrap(), snap);
    assert!(parse_state(b"{}").is_err());
    let mut bad_event = snap;
    bad_event.subscriptions.values_mut().next().unwrap().events = vec!["modify".into()];
    assert!(parse_state(&serde_json::to_vec(&StateFile { push: bad_event }).unwrap()).is_err());
}

#[test]
fn sender_accepts_empty_scope_and_counts_above_new_limits() {
    let mut snap = snapshot(1);
    let id = "a".repeat(32);
    // Existing state may contain an empty scope or more records than a later
    // lowered config; sender must still read it. Guest is sole writer.
    snap.subscriptions.get_mut(&id).unwrap().locations = "".into();
    snap.config.max_subscriptions = 1;
    snap.config.max_outbox = 1;
    let bytes = serde_json::to_vec(&StateFile { push: snap.clone() }).unwrap();
    assert_eq!(parse_state(&bytes).unwrap(), snap);
    let mut over = snapshot(1);
    let b = "b".repeat(32);
    over.subscriptions.insert(b.clone(), record(&b));
    over.outbox.insert(b, pending(1, 0, 0));
    over.config.max_subscriptions = 1;
    over.config.max_outbox = 1;
    let bytes = serde_json::to_vec(&StateFile { push: over.clone() }).unwrap();
    assert_eq!(parse_state(&bytes).unwrap(), over);
    let mut bad = snapshot(1);
    bad.config.max_subscriptions = 0;
    assert!(parse_state(&serde_json::to_vec(&StateFile { push: bad }).unwrap()).is_err());
}

#[test]
fn receipt_identity_and_filename_match_the_consumer() {
    let r = receipt(Outcome::Ack, 3, 0, 0);
    let bytes = serde_json::to_vec(&r).unwrap();
    assert_eq!(parse_receipt(&bytes).unwrap(), r);
    assert!(valid_receipt(&r));
    assert!(receipt_name(&r).ends_with(&format!("-{}.json", r.record_hash)));
    let mut retry = r.clone();
    retry.outcome = Outcome::Retry;
    assert!(!valid_receipt(&retry));
    retry.attempts = 1;
    retry.next_at = 10;
    assert!(valid_receipt(&retry));
    let mut zero = r;
    zero.generation = 0;
    assert!(!valid_receipt(&zero));
}

#[test]
fn record_hash_is_the_exact_compact_array() {
    let r = record(&"a".repeat(32));
    let expected = {
        use sha2::{Digest, Sha256};
        let bytes = serde_json::to_vec(&[&r.endpoint, &r.keys.p256dh, &r.keys.auth, &r.cap_hash]).unwrap();
        let mut out = String::new();
        for b in Sha256::digest(&bytes) {
            out.push_str(&format!("{b:02x}"));
        }
        out
    };
    assert_eq!(
        record_hash(&r.endpoint, &r.keys.p256dh, &r.keys.auth, &r.cap_hash),
        expected
    );
}

#[test]
fn receipts_are_atomic_complete_and_lock_excludes_second_sender() {
    let dir = temp("receipt");
    let store = ReceiptStore::open(dir.clone()).unwrap();
    let crashed = dir.join(format!(".{}.tmp", std::process::id()));
    std::fs::write(&crashed, b"partial").unwrap();
    write_receipt(store.dir(), &receipt(Outcome::Ack, 3, 0, 0)).unwrap();
    assert!(!crashed.exists());
    write_receipt(store.dir(), &receipt(Outcome::Ack, 3, 0, 0)).unwrap();
    let listed = store.list().unwrap();
    assert_eq!(listed.len(), 1);
    assert!(!listed[0].0.file_name().unwrap().to_string_lossy().starts_with('.'));
    let loaded = &listed[0].1;
    assert_eq!(listed[0].0.file_name().unwrap().to_string_lossy(), receipt_name(loaded));
    // stale temp from a dead sender is ignored/cleaned and does not block.
    std::fs::write(dir.join(".dead.tmp"), b"partial").unwrap();
    let listed = store.list().unwrap();
    assert_eq!(listed.len(), 1);
    let first = Lock::acquire(&dir).unwrap();
    assert!(Lock::acquire(&dir).is_err());
    drop(first);
    assert!(Lock::acquire(&dir).is_ok());
}

#[test]
fn apply_requires_exact_generation_and_record_identity() {
    let mut snap = snapshot(2);
    assert_eq!(apply(&mut snap, &receipt(Outcome::Ack, 1, 0, 0), 12), Applied::Ignored);
    let mut changed = snap.clone();
    changed
        .subscriptions
        .get_mut(&"a".repeat(32))
        .unwrap()
        .endpoint = "https://push.example.com/other".into();
    assert_eq!(apply(&mut changed, &receipt(Outcome::Ack, 2, 0, 0), 12), Applied::Ignored);
    assert_eq!(apply(&mut snap, &receipt(Outcome::Ack, 2, 0, 0), 12), Applied::Acked);
    assert!(snap.outbox.is_empty());
}

#[test]
fn retry_advances_then_retires_at_limit() {
    let mut snap = snapshot(2);
    snap.outbox.get_mut(&"a".repeat(32)).unwrap().attempts = 2;
    assert_eq!(apply(&mut snap, &receipt(Outcome::Retry, 2, 2, 99), 12), Applied::Ignored);
    assert_eq!(apply(&mut snap, &receipt(Outcome::Retry, 2, 3, 99), 12), Applied::Retried);
    assert_eq!(snap.outbox.values().next().unwrap().attempts, 3);
    assert_eq!(
        apply(&mut snap, &receipt(Outcome::Retry, 2, 12, 99), 12),
        Applied::Retired("a".repeat(32))
    );
    assert!(snap.outbox.is_empty() && snap.subscriptions.is_empty());
}

#[test]
fn backoff_is_historical_and_bounded() {
    assert_eq!((backoff(1), backoff(2), backoff(3)), (1000, 2000, 4000));
    assert_eq!(backoff(1000), 30 * 60 * 1000);
}

fn deliver_with(status: u16) -> (Delivery, Vec<webpush_sender::push::PushRequest>) {
    let cfg = config(std::path::Path::new("/nonexistent"));
    let transport = FakeTransport::new(status);
    let clock = TestClock(Cell::new(1000));
    let outcome = deliver(
        &record(&"a".repeat(32)),
        &pending(4, 1, 0),
        &vapid_key(&vapid()).unwrap(),
        &cfg,
        &public(),
        &transport,
        &TestRng(3),
        &clock,
    );
    (outcome, transport.requests())
}

#[test]
fn delivery_is_generic_and_status_mapped() {
    let (outcome, requests) = deliver_with(201);
    assert_eq!(outcome, Delivery::Ack);
    assert!(requests[0].authorization.starts_with("vapid "));
    assert_eq!(
        requests[0].topic,
        webpush_sender::push::topic_for(&[2u8; 16], 4, "a".repeat(32).as_bytes())
    );
    assert_eq!(deliver_with(404).0, Delivery::Retire);
    assert_eq!(deliver_with(410).0, Delivery::Retire);
    assert_eq!(
        deliver_with(400).0,
        Delivery::Retry {
            attempts: 2,
            next_at: 3000
        }
    );
    assert_eq!(
        deliver_with(401).0,
        Delivery::Retry {
            attempts: 2,
            next_at: 3000
        }
    );
    assert_eq!(
        deliver_with(403).0,
        Delivery::Retry {
            attempts: 2,
            next_at: 3000
        }
    );
    assert_eq!(
        deliver_with(500).0,
        Delivery::Retry {
            attempts: 2,
            next_at: 3000
        }
    );
}

#[test]
fn blocked_endpoint_retires_but_dns_and_transport_failures_retry() {
    let cfg = config(std::path::Path::new("/nonexistent"));
    let clock = TestClock(Cell::new(0));
    let loopback = TestResolver(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]);
    let no_public = deliver(
        &record(&"a".repeat(32)),
        &pending(1, 0, 0),
        &vapid_key(&vapid()).unwrap(),
        &cfg,
        &loopback,
        &FakeTransport::new(201),
        &TestRng(3),
        &clock,
    );
    assert_eq!(no_public, Delivery::Retry { attempts: 1, next_at: 1000 });
    let mixed = TestResolver(vec![IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))]);
    let mixed_outcome = deliver(
        &record(&"a".repeat(32)),
        &pending(1, 0, 0),
        &vapid_key(&vapid()).unwrap(),
        &cfg,
        &mixed,
        &FakeTransport::new(201),
        &TestRng(3),
        &clock,
    );
    assert_eq!(mixed_outcome, Delivery::Ack);
    struct ErrResolver;
    impl Resolver for ErrResolver {
        fn resolve(&self, _: &str) -> Result<Vec<IpAddr>, webpush_sender::error::IoFailure> {
            Err(webpush_sender::error::IoFailure)
        }
    }
    let dns = deliver(
        &record(&"a".repeat(32)),
        &pending(1, 0, 0),
        &vapid_key(&vapid()).unwrap(),
        &cfg,
        &ErrResolver,
        &FakeTransport::new(201),
        &TestRng(3),
        &clock,
    );
    assert_eq!(dns, Delivery::Retry { attempts: 1, next_at: 1000 });
    struct FailTransport;
    impl webpush_sender::push::PushTransport for FailTransport {
        fn send(&self, _: &webpush_sender::push::PushRequest) -> Result<webpush_sender::push::Reply, webpush_sender::error::IoFailure> {
            Err(webpush_sender::error::IoFailure)
        }
    }
    let io = deliver(
        &record(&"a".repeat(32)),
        &pending(1, 0, 0),
        &vapid_key(&vapid()).unwrap(),
        &cfg,
        &public(),
        &FailTransport,
        &TestRng(3),
        &clock,
    );
    assert_eq!(io, Delivery::Retry { attempts: 1, next_at: 1000 });
}

#[test]
fn exhausted_retry_becomes_explicit_retire_receipt() {
    let dir = temp("exhausted");
    let mut cfg = config(&dir);
    cfg.max_attempts = 2;
    // pending already attempted once; next failure reaches max => retire.
    let mut snap = snapshot(1);
    snap.outbox.get_mut(&"a".repeat(32)).unwrap().attempts = 1;
    std::fs::write(&cfg.push_state, serde_json::to_vec(&StateFile { push: snap }).unwrap()).unwrap();
    let store = ReceiptStore::open(cfg.receipt_dir.clone()).unwrap();
    let transport = FakeTransport::new(500);
    let sender = Sender {
        cfg: &cfg,
        resolver: &public(),
        transport: &transport,
        rng: &TestRng(3),
        clock: &TestClock(Cell::new(1000)),
    };
    let report = sender.run_once(&store).unwrap();
    assert_eq!((report.retried, report.retired), (0, 1));
    let listed = store.list().unwrap();
    assert_eq!(listed.len(), 1);
    let receipt = &listed[0].1;
    assert_eq!(receipt.outcome, Outcome::Retire);
    assert_eq!(receipt.attempts, 2);
    assert_eq!(receipt.next_at, 0);
}

#[test]
fn full_cycle_acks_without_mutating_authoritative_state() {
    let dir = temp("run");
    let cfg = config(&dir);
    write_state(&cfg.push_state, 1);
    let before = std::fs::read(&cfg.push_state).unwrap();
    let store = ReceiptStore::open(cfg.receipt_dir.clone()).unwrap();
    let transport = FakeTransport::new(201);
    let sender = Sender {
        cfg: &cfg,
        resolver: &public(),
        transport: &transport,
        rng: &TestRng(3),
        clock: &TestClock(Cell::new(0)),
    };
    let report = sender.run_once(&store).unwrap();
    assert_eq!((report.due, report.acked), (1, 1));
    assert_eq!(std::fs::read(&cfg.push_state).unwrap(), before);
    assert_eq!(store.list().unwrap().len(), 1);
}

#[test]
fn stale_ack_does_not_suppress_a_newer_generation() {
    let dir = temp("stale");
    let cfg = config(&dir);
    write_state(&cfg.push_state, 2);
    let store = ReceiptStore::open(cfg.receipt_dir.clone()).unwrap();
    write_receipt(store.dir(), &receipt(Outcome::Ack, 1, 0, 0)).unwrap();
    let transport = FakeTransport::new(201);
    let sender = Sender {
        cfg: &cfg,
        resolver: &public(),
        transport: &transport,
        rng: &TestRng(3),
        clock: &TestClock(Cell::new(0)),
    };
    assert_eq!(sender.run_once(&store).unwrap().acked, 1);
    assert_eq!(transport.requests().len(), 1);
}

#[test]
fn crypto_failure_is_retry_not_immediate_retire() {
    let cfg = config(std::path::Path::new("/nonexistent"));
    let clock = TestClock(Cell::new(1000));
    let mut bad = record(&"a".repeat(32));
    bad.keys.p256dh = "AAAA".into();
    let outcome = deliver(
        &bad,
        &pending(1, 0, 0),
        &vapid_key(&vapid()).unwrap(),
        &cfg,
        &public(),
        &FakeTransport::new(201),
        &TestRng(3),
        &clock,
    );
    assert_eq!(
        outcome,
        Delivery::Retry {
            attempts: 1,
            next_at: 2000
        }
    );
}

#[test]
fn due_respects_deadline_order_and_bound() {
    let mut snap = snapshot(3);
    let b = "b".repeat(32);
    snap.subscriptions.insert(b.clone(), record(&b));
    snap.outbox.insert(b.clone(), pending(2, 1, 10));
    snap.outbox.get_mut(&"a".repeat(32)).unwrap().next_at = 5;
    let ready = due(&snap, 10, 1);
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].0, "a".repeat(32));
    assert!(due(&snap, 4, 10).is_empty());
}

#[test]
fn vapid_key_comes_from_the_same_snapshot_and_is_pair_checked() {
    assert_eq!(vapid_key(&vapid()).unwrap().public_bytes().len(), 65);
    let mut bad = vapid();
    bad.private_key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into();
    assert!(vapid_key(&bad).is_err());
}

fn external_fixture(snap: &PushSnapshot) -> Fixture {
    let r = snap.subscriptions.values().next().unwrap();
    Fixture {
        schema: crate::external::SCHEMA.into(),
        endpoint_sha256: sha256_hex(r.endpoint.as_bytes()),
        p256dh_sha256: sha256_hex(r.keys.p256dh.as_bytes()),
        auth_sha256: sha256_hex(r.keys.auth.as_bytes()),
        allowed_hosts: vec!["push.example.com".into()],
        vapid_subject: "mailto:ops@example.invalid".into(),
        ttl_secs: 60,
        topic: "02".repeat(16),
        max_attempts: 12,
    }
}

#[test]
fn external_gate_requires_explicit_opt_in() {
    assert!(!opt_in(None));
    assert!(!opt_in(Some("true")));
    assert!(!opt_in(Some("0")));
    assert!(opt_in(Some("1")));
}

#[test]
fn external_fixture_is_strict_and_carries_no_subscription_secrets() {
    let snap = snapshot(1);
    let good = external_fixture(&snap);
    assert!(valid_fixture(&good));
    assert_eq!(parse_fixture(&serde_json::to_vec(&good).unwrap()).unwrap(), good);
    assert!(!valid_fixture(&Fixture {
        schema: "other".into(),
        ..good.clone()
    }));
    assert!(!valid_fixture(&Fixture {
        endpoint_sha256: "A".repeat(64),
        ..good.clone()
    }));
    assert!(!valid_fixture(&Fixture {
        allowed_hosts: vec!["127.0.0.1".into()],
        ..good.clone()
    }));
    assert!(!valid_fixture(&Fixture {
        allowed_hosts: vec!["*.example.com".into()],
        ..good.clone()
    }));
    assert!(!valid_fixture(&Fixture {
        allowed_hosts: vec!["PUSH.EXAMPLE.COM".into()],
        ..good.clone()
    }));
    assert!(!valid_fixture(&Fixture {
        vapid_subject: "ops@example.invalid".into(),
        ..good.clone()
    }));
    assert!(!valid_fixture(&Fixture {
        ttl_secs: 0,
        ..good.clone()
    }));
    assert!(!valid_fixture(&Fixture {
        topic: "zz".repeat(16),
        ..good.clone()
    }));
    assert!(!valid_fixture(&Fixture {
        max_attempts: 0,
        ..good
    }));
    assert!(parse_fixture(&vec![b' '; crate::external::MAX_FIXTURE + 1]).is_err());
}

#[test]
fn external_due_record_binds_exactly_one_guest_wake() {
    let snap = snapshot(1);
    let fixture = external_fixture(&snap);
    let (id, wake, subscription) = due_record(&snap, &fixture, 0).unwrap();
    assert_eq!(id, "a".repeat(32));
    assert_eq!(wake.generation, 1);
    assert_eq!(subscription.endpoint, "https://push.example.com/sub");

    let mut future = snap.clone();
    future.outbox.get_mut(&"a".repeat(32)).unwrap().next_at = 10;
    assert!(due_record(&future, &fixture, 0).is_err());

    let mut two = snap.clone();
    let b = "b".repeat(32);
    two.subscriptions.insert(b.clone(), record(&b));
    two.outbox.insert(b, pending(1, 0, 0));
    assert!(due_record(&two, &fixture, 0).is_err());

    let mismatched = Fixture {
        endpoint_sha256: "0".repeat(64),
        ..fixture.clone()
    };
    assert!(due_record(&snap, &mismatched, 0).is_err());
    let foreign = Fixture {
        allowed_hosts: vec!["other.example.com".into()],
        ..fixture.clone()
    };
    assert!(due_record(&snap, &foreign, 0).is_err());

    let mut insecure = snap.clone();
    insecure
        .subscriptions
        .get_mut(&"a".repeat(32))
        .unwrap()
        .endpoint = "http://push.example.com/sub".into();
    let insecure_fixture = external_fixture(&insecure);
    assert!(due_record(&insecure, &insecure_fixture, 0).is_err());
}

#[test]
fn external_record_hash_helpers_are_deterministic_sha256() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(sha256_hex(b"abc"), sha256_hex(b"abc"));
    assert_ne!(sha256_hex(b"abc"), sha256_hex(b"abd"));
}
