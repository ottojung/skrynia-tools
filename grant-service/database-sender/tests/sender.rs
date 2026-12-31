use grant_delivery::testkit::{FixedClock, FixedRng};
use skrynia_grant_database::{Metadata, ObjectVersion};
use skrynia_grant_database_sender::{Config, Sender};
use skrynia_grant_model::{self as model, Random, digest};
use skrynia_grant_push::{Keys, PushConfig};
use skrynia_sqlite_provider::Database;
use std::net::{IpAddr, Ipv4Addr};
use webpush_sender::{
    error::IoFailure,
    push::{FakeTransport, PushRequest, PushTransport, Reply},
    sub::Resolver,
};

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

struct Public;
impl Resolver for Public {
    fn resolve(&self, _: &str) -> Result<Vec<IpAddr>, IoFailure> {
        Ok(vec![IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))])
    }
}
fn config() -> Config {
    Config {
        vapid_subject: "mailto:operator@example.com".into(),
        ttl_secs: 3600,
        topic: [7; 16],
        max_attempts: 2,
        batch: 100,
    }
}
struct Fixture {
    _dir: tempfile::TempDir,
    metadata: Metadata<Database>,
    user: String,
}
impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let m = Metadata::new(Database::initialize(&dir.path().join("grant.db")).unwrap());
        m.initialize().unwrap();
        let mut random = Entropy(42);
        let root = m.startup(&mut random).unwrap().unwrap();
        let user = m
            .issue(&root.id, &root.issuer_token, &mut random)
            .unwrap()
            .user_token;
        m.startup_push(PushConfig::default(), &mut random).unwrap();
        let key = m.vapid().unwrap();
        m.subscribe(
            Some(&user),
            "board/*",
            None,
            "https://example.com/push",
            Keys {
                p256dh: key,
                auth: "AAAAAAAAAAAAAAAAAAAAAA".into(),
            },
            None,
            &mut random,
        )
        .unwrap();
        Self {
            _dir: dir,
            metadata: m,
            user,
        }
    }
    fn write(&self, key: &str) {
        let version = self.metadata.reserve_version(0).unwrap();
        self.metadata.reserve_upload_bytes(&version, 0, 1).unwrap();
        let v = ObjectVersion {
            version,
            bytes: 1,
            sha256: digest(b"x"),
        };
        self.metadata.create(&self.user, key, &v).unwrap();
    }
    fn run<T: PushTransport>(
        &self,
        transport: &T,
        time: u64,
    ) -> skrynia_grant_database_sender::Report {
        Sender {
            metadata: &self.metadata,
            cfg: &config(),
            resolver: &Public,
            transport,
            rng: &FixedRng(3),
            clock: &FixedClock(time),
        }
        .run_once()
        .unwrap()
    }
}
#[test]
fn ack_is_durable_and_does_not_replay_after_reopen() {
    let f = Fixture::new();
    f.write("board/one");
    let t = FakeTransport::new(201);
    assert_eq!(f.run(&t, 1000).acked, 1);
    let requests = t.requests();
    assert_eq!(requests.len(), 1);
    assert!(!requests[0].body.is_empty());
    assert_eq!(requests[0].ttl, 3600);
    let reopened = Metadata::new(Database::initialize(&f._dir.path().join("grant.db")).unwrap());
    assert!(reopened.due(1000, 100).unwrap().is_empty());
    assert_eq!(f.run(&t, 1000).due, 0);
    assert_eq!(t.requests().len(), 1);
}
#[test]
fn retry_deadline_and_exhaustion_are_durable() {
    let f = Fixture::new();
    f.write("board/one");
    let t = FakeTransport::new(503);
    assert_eq!(f.run(&t, 1000).retried, 1);
    assert_eq!(f.run(&t, 1999).due, 0);
    assert_eq!(f.run(&t, 2000).retired, 1);
    f.write("board/two");
    assert_eq!(f.run(&t, 5000).due, 0);
    assert_eq!(t.requests().len(), 2);
}
struct Racing<'a>(&'a Fixture);
impl PushTransport for Racing<'_> {
    fn send(&self, _: &PushRequest) -> Result<Reply, IoFailure> {
        self.0.write("board/new");
        Ok(Reply {
            status: 201,
            retry_after_ms: None,
        })
    }
}
#[test]
fn new_generation_during_network_delivery_survives_old_ack() {
    let f = Fixture::new();
    f.write("board/one");
    let old = f
        .metadata
        .due(1000, 100)
        .unwrap()
        .pop()
        .unwrap()
        .pending
        .generation;
    assert_eq!(f.run(&Racing(&f), 1000).stale, 1);
    let pending = f.metadata.due(1000, 100).unwrap().pop().unwrap();
    assert!(pending.pending.generation > old);
    assert_eq!(f.run(&FakeTransport::new(201), 1000).acked, 1);
    assert!(f.metadata.due(1000, 100).unwrap().is_empty());
}

#[path = "tls/mod.rs"]
mod tls;
