use super::{Database, Reclaimer, upkeep::Upkeep};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(super) fn run(mut collector: Reclaimer<Database>, mut upkeep: Upkeep) {
    loop {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_millis()
            .try_into()
            .expect("system clock range");
        // Replaced files stay while a replica fetches them.
        let hold = upkeep.shared.as_ref().and_then(|s| s.holds.oldest());
        if let Err(e) = upkeep.run() {
            eprintln!("replication upkeep: {e}");
        }
        if collector.tick(now, 100, hold).is_err() {
            eprintln!("reclaimer failed");
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
