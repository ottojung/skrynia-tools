use super::*;
use skrynia_grant_database::reclaim::Reclaimer;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The real collector, running beside the requests until stopped.
pub struct Collector {
    stop: Arc<AtomicBool>,
    thread: thread::JoinHandle<()>,
}

impl Collector {
    pub fn start(s: &Stack) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let metadata = Metadata::new(s.database.clone());
        let mut c = Reclaimer::new(metadata, s.versions()).unwrap();
        let now = || {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            now.unwrap().as_millis() as u64
        };
        let thread = thread::spawn(move || {
            while !stopped.load(Ordering::Acquire) {
                c.tick(now(), 32, None).unwrap();
                thread::sleep(Duration::from_millis(25));
            }
            c.tick(now(), 32, None).unwrap();
        });
        Self { stop, thread }
    }

    pub fn stop(self) {
        self.stop.store(true, Ordering::Release);
        self.thread.join().unwrap();
    }
}
