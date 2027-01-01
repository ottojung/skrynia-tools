use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const HOLD: Duration = Duration::from_secs(600);
const LONGEST_HOLD: Duration = Duration::from_secs(6 * 3600);

/// A replica is fetching the files of a checkpoint at or after this sequence.
struct Hold {
    sequence: i64,
    since: Instant,
    until: Instant,
}

/// Which checkpoints other hosts are fetching.
#[derive(Default)]
pub struct Holds(Mutex<HashMap<String, Hold>>);

impl Holds {
    /// The oldest checkpoint whose files must stay on disk.
    pub fn oldest(&self) -> Option<i64> {
        let mut holds = self.0.lock().unwrap();
        let now = Instant::now();
        holds.retain(|_, h| h.until > now);
        holds.values().map(|h| h.sequence).min()
    }

    pub(super) fn begin(&self, name: &str, sequence: i64) {
        let now = Instant::now();
        self.0.lock().unwrap().insert(
            name.into(),
            Hold {
                sequence,
                since: now,
                until: now + HOLD,
            },
        );
    }

    /// Also covers sending this many bytes at 50 kB/s, after everything that
    /// was asked for before. Several files share one link.
    pub(super) fn renew(&self, name: &str, bytes: u64) {
        let (mut holds, now) = (self.0.lock().unwrap(), Instant::now());
        if let Some(h) = holds.get_mut(name) {
            let sent = h.until.max(now + HOLD) + Duration::from_secs(bytes / 50_000);
            h.until = sent.min(h.since + LONGEST_HOLD);
        }
    }

    /// The replica has installed this position.
    pub(super) fn release(&self, name: &str, installed: i64) {
        let mut holds = self.0.lock().unwrap();
        if holds.get(name).is_some_and(|h| h.sequence <= installed) {
            holds.remove(name);
        }
    }
}

#[test]
fn files_sent_side_by_side_each_add_their_time() {
    let holds = Holds::default();
    holds.begin("b", 1);
    let until = |h: &Holds| h.0.lock().unwrap()["b"].until;
    let begun = until(&holds);
    for bytes in [8_000_000, 8_000_000, 1] {
        holds.renew("b", bytes);
    }
    assert!(until(&holds) >= begun + Duration::from_secs(320));
}
