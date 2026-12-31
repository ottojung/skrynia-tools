use super::*;

mod settle;
use settle::{settle, signed};

impl<E: Executor> Metadata<E> {
    /// Trusted local delivery result, applied conditionally to the same
    /// generation and subscription identity. No receipt JSON files.
    pub fn apply_receipt(&self, receipt: &Receipt) -> Result<bool> {
        if !receipt.valid() {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Read);
        p.add(
            &format!("{DELIVERY_SELECT} WHERE s.id=?1"),
            vec![cell(&receipt.id)],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[0].rows.as_slice() else {
            return Ok(false);
        };
        let current = delivery(row)?;
        if current.pending.generation != receipt.generation
            || record_hash(&current.subscription) != receipt.record_hash
        {
            return Ok(false);
        }
        let sub = current.subscription;
        let mut p = Plan::new(Mode::Write);
        p.require("SELECT 1 FROM subscriptions s JOIN outbox o ON o.subscription=s.id WHERE s.id=?1 AND o.generation=?2 AND s.endpoint=?3 AND s.p256dh=?4 AND s.auth=?5 AND s.cap_hash=?6",
            vec![cell(&receipt.id),signed(receipt.generation)?,cell(sub.endpoint),cell(sub.keys.p256dh),cell(sub.keys.auth),cell(sub.cap_hash)],Error::Push("stale_receipt"));
        settle(&mut p, receipt)?;
        match p.run(&self.executor) {
            Ok(_) => Ok(true),
            Err(Error::Push("stale_receipt")) => Ok(false),
            Err(e) => Err(e),
        }
    }
}
