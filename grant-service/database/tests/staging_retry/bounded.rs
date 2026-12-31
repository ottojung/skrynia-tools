use super::*;

struct Unavailable {
    calls: Arc<AtomicUsize>,
    definitive_busy: bool,
}

impl Executor for Unavailable {
    fn execute(&self, _: &Batch, _: usize) -> Result<Reply, NoReply> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.definitive_busy {
            Ok(Reply::Rejected {
                step: 0,
                code: "busy".into(),
            })
        } else {
            Err(NoReply)
        }
    }
}

#[test]
fn retry_is_bounded_and_never_replays_allocation_or_definitive_denial() {
    let calls = Arc::new(AtomicUsize::new(0));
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
