use super::{Database, Failure, admission, batch, response};
use crate::{Batch, MAX_FRAME, Mode};

impl Database {
    // Publication is an external metadata effect. It must hold the same
    // short admission guard as ordinary write transactions, from its
    // authorization snapshot through the durable hard-link change.
    pub(crate) fn writer_guard(&self) -> Result<std::sync::MutexGuard<'_, ()>, Failure> {
        self.writers.lock().map_err(|_| Failure::Frame)
    }

    /// Input and output bounds are enforced before commit. A result that
    /// cannot fit the caller's output buffer rolls back rather than committing
    /// an operation whose acknowledgement cannot be returned.
    pub fn transact(&self, raw: &[u8], output_capacity: usize) -> Result<Vec<u8>, Failure> {
        if raw.len() > MAX_FRAME || !(128..=MAX_FRAME).contains(&output_capacity) {
            return Err(Failure::Frame);
        }
        let batch: Batch = serde_json::from_slice(raw).map_err(|_| Failure::Frame)?;
        // SQLite admits one writer at a time. Queue local write transactions
        // rather than making every request race for the WAL writer lock.
        // Reads never take this lock; neither do uploads or network I/O.
        let _writer = if matches!(batch.mode, Mode::Write) {
            Some(self.writer_guard()?)
        } else {
            None
        };
        let mut conn = self.connect(batch.mode)?;
        let Some(tx) = admission::begin(&mut conn, batch.mode)? else {
            return response::rejected(0, "busy", output_capacity);
        };
        batch::execute(
            tx,
            &batch,
            matches!(batch.mode, Mode::Write),
            output_capacity,
        )
    }
}

#[cfg(all(test, feature = "publication-ffi"))]
mod order_test;
