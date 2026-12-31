use super::*;
use std::sync::{Arc, atomic::*};

#[derive(Default, Debug, Clone, Copy)]
pub struct Work {
    pub steps: u64,
    pub read: u64,
    pub batch: u64,
    pub files: u64,
}

/// Counts database steps and bytes read by this thread.
pub struct Meter {
    steps: Arc<AtomicU64>,
    read: u64,
}

impl Meter {
    pub fn start(connections: [&Connection; 2]) -> Self {
        let steps = Arc::new(AtomicU64::new(0));
        for c in connections {
            let steps = steps.clone();
            let count = move || {
                steps.fetch_add(1, Ordering::Relaxed);
                false
            };
            c.progress_handler(1, Some(count));
        }
        Self {
            steps,
            read: thread_reads(),
        }
    }

    pub fn work(&self, batch: u64, files: usize) -> Work {
        Work {
            steps: self.steps.load(Ordering::Relaxed),
            read: thread_reads() - self.read,
            batch,
            files: files as u64,
        }
    }
}

fn thread_reads() -> u64 {
    let io = fs::read_to_string("/proc/thread-self/io").unwrap();
    io.lines()
        .find_map(|l| l.strip_prefix("rchar: "))
        .unwrap()
        .parse()
        .unwrap()
}
