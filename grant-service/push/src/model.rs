use crate::Vapid;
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
pub struct Subscription {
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

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushState {
    pub vapid: Option<Vapid>,
    pub config: crate::PushConfig,
    pub subscriptions: BTreeMap<String, Subscription>,
    pub outbox: BTreeMap<String, Pending>,
    // Prevent a delayed delivery receipt from acknowledging a new wake
    // after an earlier pending entry has already been removed.
    pub generation: u64,
}
