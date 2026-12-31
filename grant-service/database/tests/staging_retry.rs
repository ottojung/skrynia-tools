use skrynia_grant_database::{Error, Executor, Metadata};
use skrynia_sqlite_provider::{Batch, Database, Reply};
use std::sync::atomic::{AtomicUsize, Ordering};

struct LoseReply {
    db: Database,
    calls: AtomicUsize,
}
impl Executor for LoseReply {
    fn execute(&self, batch: &Batch, capacity: usize) -> Result<Reply, ()> {
        let reply = self.db.execute(batch, capacity)?;
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            Err(())
        } else {
            Ok(reply)
        }
    }
}

#[test]
fn replay_lost_staging_ack_is_monotonic_and_cannot_revive_retired_name() {
    let temp = tempfile::tempdir().unwrap();
    let db = Database::initialize(&temp.path().join("grant.db")).unwrap();
    let normal = Metadata::new(db.clone());
    normal.initialize().unwrap();
    normal.configure_staging(100, 2).unwrap();
    let version = normal.reserve_version(0).unwrap();
    let retry = Metadata::new(LoseReply {
        db: db.clone(),
        calls: AtomicUsize::new(0),
    });
    retry.reserve_upload_bytes(&version, 10, 70).unwrap();
    assert_eq!(normal.staging_budget().unwrap().bytes, 70);
    let retry = Metadata::new(LoseReply {
        db: db.clone(),
        calls: AtomicUsize::new(0),
    });
    retry.renew_version(&version, 20).unwrap();
    normal.abandon_version(&version).unwrap();
    let retry = Metadata::new(LoseReply {
        db: db.clone(),
        calls: AtomicUsize::new(0),
    });
    assert_eq!(retry.renew_version(&version, 30), Err(Error::Busy));
    assert_eq!(normal.staging_budget().unwrap().bytes, 70);
    normal.acknowledge_retired(&version).unwrap();
    assert_eq!(normal.staging_budget().unwrap().bytes, 0);
}

struct Unavailable {
    calls: std::sync::Arc<AtomicUsize>,
    definitive_busy: bool,
}
impl Executor for Unavailable {
    fn execute(&self, _: &Batch, _: usize) -> Result<Reply, ()> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.definitive_busy {
            Ok(Reply::Rejected {
                step: 0,
                code: "busy".into(),
            })
        } else {
            Err(())
        }
    }
}

#[test]
fn retry_is_bounded_and_never_replays_allocation_or_definitive_denial() {
    let calls = std::sync::Arc::new(AtomicUsize::new(0));
    let m = Metadata::new(Unavailable {
        calls: calls.clone(),
        definitive_busy: false,
    });
    let version = "a".repeat(32);
    assert_eq!(m.reserve_upload_bytes(&version, 0, 1), Err(Error::Database));
    assert_eq!(calls.swap(0, Ordering::SeqCst), 2);
    assert_eq!(m.reserve_version(0), Err(Error::Database));
    assert_eq!(calls.swap(0, Ordering::SeqCst), 1);
    let m = Metadata::new(Unavailable {
        calls: calls.clone(),
        definitive_busy: true,
    });
    assert_eq!(m.renew_version(&version, 0), Err(Error::Busy));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
