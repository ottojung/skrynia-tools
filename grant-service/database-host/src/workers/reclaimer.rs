use super::{Database, Reclaimer};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(super) fn run(mut collector: Reclaimer<Database>) {
    loop {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_millis()
            .try_into()
            .expect("system clock range");
        if collector.tick(now, 100, None).is_err() {
            eprintln!("reclaimer failed");
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
