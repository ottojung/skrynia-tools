use crate::{PushError, PushState, Subscription};
use serde::{Deserialize, Serialize};
use skrynia_grant_model::{State, digest};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Ack,
    Retry,
    Retire,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Receipt {
    pub id: String,
    pub generation: u64,
    pub outcome: Outcome,
    pub attempts: u32,
    pub next_at: u64,
    pub record_hash: String,
}
fn hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub fn record_hash(s: &Subscription) -> String {
    digest(
        &serde_json::to_vec(&[&s.endpoint, &s.keys.p256dh, &s.keys.auth, &s.cap_hash])
            .expect("string serialization"),
    )
}
impl Receipt {
    pub fn valid(&self) -> bool {
        hex(&self.id, 32)
            && hex(&self.record_hash, 64)
            && self.generation > 0
            && match self.outcome {
                Outcome::Ack => self.attempts == 0 && self.next_at == 0,
                Outcome::Retry => self.attempts > 0 && self.next_at > 0,
                Outcome::Retire => self.next_at == 0,
            }
    }
    pub fn name(&self) -> String {
        let outcome = match self.outcome {
            Outcome::Ack => "ack",
            Outcome::Retry => "retry",
            Outcome::Retire => "retire",
        };
        format!(
            "{}-{:020}-{outcome}-{:010}-{:020}-{}.json",
            self.id, self.generation, self.attempts, self.next_at, self.record_hash
        )
    }
}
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
