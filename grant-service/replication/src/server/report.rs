use super::store;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Status {
    pub release: String,
    pub name: String,
    pub role: store::Role,
    /// A leader that waits for its operator does not serve.
    pub serving: bool,
    pub term: i64,
    pub sequence: i64,
    pub terms: Vec<(i64, i64)>,
    /// The host that may lead next, once it has this sequence.
    pub handover: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Seen {
    pub name: String,
    pub role: store::Role,
    pub serving: bool,
    pub term: i64,
    pub sequence: i64,
}
