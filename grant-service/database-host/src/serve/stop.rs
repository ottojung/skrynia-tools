use std::{
    sync::{Arc, atomic::*},
    time::Duration,
};
use tokio::{
    signal::unix::{SignalKind, signal},
    sync::Notify,
};

/// Less than the 10 seconds after which containers are killed.
const PATIENCE: Duration = Duration::from_secs(8);

/// How serving ends: by a planned switch, or because this process is asked to
/// stop. As the first process of a container it must see to that itself.
#[derive(Default)]
pub(super) struct Stop {
    /// Take no new calls, and finish those that run.
    pub calls: Arc<Notify>,
    serving: AtomicBool,
    asked: AtomicBool,
}

impl Stop {
    pub(super) fn on_signal() -> std::io::Result<Arc<Self>> {
        let stop = Arc::new(Self::default());
        let (found, rt) = (stop.clone(), tokio::runtime::Runtime::new()?);
        let mut asked = rt.block_on(async { signal(SignalKind::terminate()) })?;
        std::thread::spawn(move || {
            rt.block_on(asked.recv());
            eprintln!("stopping");
            found.asked.store(true, Ordering::SeqCst);
            // Nothing else needs to end well: a copy or a deletion that is cut
            // off leaves nothing half done, and the next start goes on with it.
            if found.serving.load(Ordering::SeqCst) {
                found.calls.notify_one();
                std::thread::sleep(PATIENCE);
            }
            std::process::exit(0);
        });
        Ok(stop)
    }

    pub(super) fn serving(&self) {
        self.serving.store(true, Ordering::SeqCst);
    }

    pub(super) fn asked(&self) -> bool {
        self.asked.load(Ordering::SeqCst)
    }
}
