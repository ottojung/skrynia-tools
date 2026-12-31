use super::{Outcome, Receipt, record_hash};
use crate::{PushError, PushState};
use skrynia_grant_model::State;

impl PushState {
    /// Apply a trusted local delivery result only to the exact pending
    /// generation and endpoint/key/capability identity it observed.
    /// Reapplying after a crash is harmless.
    pub fn apply_receipt(&mut self, grants: &mut State, r: &Receipt) -> Result<bool, PushError> {
        if !r.valid() {
            return Err(PushError::Internal);
        }
        let Some(current) = self.outbox.get(&r.id) else {
            return Ok(false);
        };
        let sub = self.subscriptions.get(&r.id).ok_or(PushError::Internal)?;
        if current.generation != r.generation || record_hash(sub) != r.record_hash {
            return Ok(false);
        }
        match r.outcome {
            Outcome::Ack => {
                self.outbox.remove(&r.id);
                Ok(true)
            }
            Outcome::Retire => {
                grants
                    .remove_subscription(&r.id)
                    .map_err(|_| PushError::Internal)?;
                self.reap_revoked(std::slice::from_ref(&r.id))?;
                Ok(true)
            }
            Outcome::Retry => {
                if r.attempts <= current.attempts {
                    return Ok(false);
                }
                let current = self.outbox.get_mut(&r.id).unwrap();
                current.attempts = r.attempts;
                current.next_at = r.next_at;
                Ok(true)
            }
        }
    }
}
