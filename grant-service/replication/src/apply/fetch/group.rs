use super::*;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

/// Do the same with each file, several at once: each one waits for the
/// network and the disk. Nothing new is begun after a failure. Returns which
/// ones succeeded, in any order.
pub(super) fn each(
    files: &[Named],
    at_once: usize,
    one: impl Fn(&Named) -> Result<()> + Sync,
) -> (Vec<usize>, Result<()>) {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![]));
    let failed = Mutex::new(None);
    let work = || {
        while failed.lock().unwrap().is_none() {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(file) = files.get(i) else {
                break;
            };
            match one(file) {
                Ok(()) => done.lock().unwrap().push(i),
                Err(e) => drop(failed.lock().unwrap().get_or_insert(e)),
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 1..at_once.min(files.len()) {
            s.spawn(work);
        }
        work();
    });
    let failed = failed.into_inner().unwrap();
    (done.into_inner().unwrap(), failed.map_or(Ok(()), Err))
}
