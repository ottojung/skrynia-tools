use crate::Keys;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushError {
    Named(&'static str),
    Internal,
}

impl PushError {
    pub fn name(self) -> &'static str {
        match self {
            Self::Named(n) => n,
            Self::Internal => "internal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushConfig {
    pub max_subscriptions: usize,
    pub max_outbox: usize,
}

impl Default for PushConfig {
    fn default() -> Self {
        Self {
            max_subscriptions: 2000,
            max_outbox: 10000,
        }
    }
}

#[derive(Serialize)]
pub struct SubscribeResult {
    pub id: String,
    pub capability: String,
    pub deduped: bool,
}

/// A request to create a subscription, or to refresh the one that already
/// has this endpoint, scope and event set.
pub struct Registration<'a> {
    pub token: Option<&'a str>,
    pub capability: Option<&'a str>,
    pub locations: &'a str,
    pub events: Option<Vec<String>>,
    pub endpoint: &'a str,
    pub keys: Keys,
}
