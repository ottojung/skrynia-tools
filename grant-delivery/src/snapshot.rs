//! Nested grant-service snapshot: `state.json` is `{grants, push}` and the
//! sender consumes only the `push` field directly.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keys {
    pub p256dh: String,
    pub auth: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Record {
    pub id: String,
    pub grant_id: String,
    pub locations: String,
    pub events: Vec<String>,
    pub endpoint: String,
    pub keys: Keys,
    pub cap_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pending {
    pub generation: u64,
    pub attempts: u32,
    pub next_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Vapid {
    pub private_key: String,
    pub public_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushConfig {
    pub max_subscriptions: usize,
    pub max_outbox: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushSnapshot {
    pub vapid: Option<Vapid>,
    pub config: PushConfig,
    pub subscriptions: BTreeMap<String, Record>,
    pub outbox: BTreeMap<String, Pending>,
    pub generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateFile {
    pub push: PushSnapshot,
}

fn hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn event(s: &str) -> bool {
    matches!(s, "create" | "replace" | "delete")
}

pub fn valid(s: &PushSnapshot) -> bool {
    s.config.max_subscriptions > 0
        && s.config.max_subscriptions <= 1_000_000
        && s.config.max_outbox > 0
        && s.config.max_outbox <= 1_000_000
        && s.subscriptions.len() <= s.config.max_subscriptions
        && s.outbox.len() <= s.config.max_outbox
        && s.subscriptions.iter().all(|(id, r)| {
            id == &r.id
                && hex(id, 32)
                && hex(&r.grant_id, 32)
                && hex(&r.cap_hash, 64)
                && !r.locations.is_empty()
                && !r.events.is_empty()
                && r.events.iter().all(|e| event(e))
                && !r.endpoint.is_empty()
                && r.endpoint.len() <= 2048
                && !r.keys.p256dh.is_empty()
                && !r.keys.auth.is_empty()
        })
        && s.outbox.iter().all(|(id, p)| {
            hex(id, 32)
                && p.generation != 0
                && p.generation <= s.generation
                && s.subscriptions.contains_key(id)
        })
}

pub fn parse(bytes: &[u8]) -> webpush_sender::Result<PushSnapshot> {
    let file: StateFile =
        serde_json::from_slice(bytes).map_err(|_| webpush_sender::Error::Wire("grant-state"))?;
    if !valid(&file.push) {
        return Err(webpush_sender::Error::Wire("grant-state-invalid"));
    }
    Ok(file.push)
}
