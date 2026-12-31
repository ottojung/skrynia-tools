use crate::{Subscription, lower_hex};
use serde::{Deserialize, Serialize};
use skrynia_grant_model::digest;

mod apply;
mod name;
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

pub fn record_hash(s: &Subscription) -> String {
    digest(
        &serde_json::to_vec(&[&s.endpoint, &s.keys.p256dh, &s.keys.auth, &s.cap_hash])
            .expect("string serialization"),
    )
}

impl Receipt {
    pub fn valid(&self) -> bool {
        lower_hex(&self.id, 32)
            && lower_hex(&self.record_hash, 64)
            && self.generation > 0
            && match self.outcome {
                Outcome::Ack => self.attempts == 0 && self.next_at == 0,
                Outcome::Retry => self.attempts > 0 && self.next_at > 0,
                Outcome::Retire => self.next_at == 0,
            }
    }
}
