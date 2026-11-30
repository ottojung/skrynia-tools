//! Mutation-lock wrapper for query-time index recovery and reads.
use super::res;
use crate::MutLock;

/// Run a locked read, mapping one failed release to IO7 without replay.
pub fn with_lock<L: MutLock, R>(
    lock: &L,
    f: impl FnOnce() -> Result<R, Vec<u8>>,
) -> Result<R, Vec<u8>> {
    match lock.try_acquire() {
        Ok(true) => {}
        Ok(false) => return Err(res::mk_err(11)),
        Err(_) => return Err(res::mk_err(7)),
    }
    struct Guard<'a, L: MutLock>(&'a L, bool);
    impl<L: MutLock> Drop for Guard<'_, L> {
        fn drop(&mut self) {
            if self.1 {
                let _ = self.0.release();
            }
        }
    }
    let mut guard = Guard(lock, true);
    let out = f();
    guard.1 = false;
    let rel = lock.release();
    match (out, rel) {
        (Ok(v), Ok(())) => Ok(v),
        (Err(e), Ok(())) => Err(e),
        (Ok(_), Err(_)) => Err(res::mk_err(7)),
        (Err(e), Err(_)) => Err(e),
    }
}
