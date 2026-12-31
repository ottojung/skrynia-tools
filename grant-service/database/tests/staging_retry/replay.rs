use super::*;

struct LoseReply {
    db: Database,
    calls: AtomicUsize,
}

impl Executor for LoseReply {
    fn execute(&self, batch: &Batch, capacity: usize) -> Result<Reply, NoReply> {
        let reply = self.db.execute(batch, capacity)?;
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            Err(NoReply)
        } else {
            Ok(reply)
        }
    }
}

fn lossy(db: &Database) -> Metadata<LoseReply> {
    Metadata::new(LoseReply {
        db: db.clone(),
        calls: AtomicUsize::new(0),
    })
}

#[test]
fn replay_lost_staging_ack_is_monotonic_and_cannot_revive_retired_name() {
    let temp = tempfile::tempdir().unwrap();
    let db = Database::initialize(&temp.path().join("grant.db")).unwrap();
    let normal = Metadata::new(db.clone());
    normal.initialize().unwrap();
    normal.configure_staging(100, 2).unwrap();
    let version = normal.reserve_version(0).unwrap();
    let retry = lossy(&db);
    retry.reserve_upload_bytes(&version, 10, 70).unwrap();
    assert_eq!(normal.staging_budget().unwrap().bytes, 70);
    let retry = lossy(&db);
    retry.renew_version(&version, 20).unwrap();
    normal.abandon_version(&version).unwrap();
    let retry = lossy(&db);
    assert_eq!(retry.renew_version(&version, 30), Err(Error::Busy));
    assert_eq!(normal.staging_budget().unwrap().bytes, 70);
    normal.acknowledge_retired(&version).unwrap();
    assert_eq!(normal.staging_budget().unwrap().bytes, 0);
}
