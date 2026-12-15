use super::{ABANDONED, ACTIVE, COMPLETE, FREE, HEADER, READY};
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};

pub(super) struct Lease<'a> {
    state: &'a AtomicU8,
    next: u8,
}
fn generation(cells: &[AtomicU8]) -> u64 {
    let mut raw = [0; 8];
    for (b, c) in raw.iter_mut().zip(&cells[1..HEADER]) {
        *b = c.load(SeqCst);
    }
    u64::from_le_bytes(raw)
}
impl<'a> Lease<'a> {
    pub(super) fn claim(cells: &'a [AtomicU8], expected: u64) -> Result<Self, String> {
        if expected == 0 || generation(cells) != expected {
            return Err("stale SQL buffer generation".into());
        }
        let state = &cells[0];
        state
            .compare_exchange(READY, ACTIVE, SeqCst, SeqCst)
            .map_err(|_| "SQL buffer not ready")?;
        let guard = Self { state, next: READY };
        // The guest might have released and reused the slot after the first
        // check but before our CAS. Recheck under exclusive ownership.
        if generation(cells) != expected {
            return Err("stale SQL buffer generation".into());
        }
        Ok(guard)
    }
    pub(super) fn accept(&mut self) {
        self.next = COMPLETE;
    }
}
impl Drop for Lease<'_> {
    fn drop(&mut self) {
        if self
            .state
            .compare_exchange(ACTIVE, self.next, SeqCst, SeqCst)
            == Err(ABANDONED)
        {
            let _ = self.state.compare_exchange(ABANDONED, FREE, SeqCst, SeqCst);
        }
    }
}
