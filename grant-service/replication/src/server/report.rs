use super::store;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Status {
    pub release: String,
    pub name: String,
    pub role: store::Role,
    /// It serves, or may and is about to. False if it waits for its operator.
    pub serving: bool,
    pub term: i64,
    pub sequence: i64,
    pub terms: Vec<(i64, i64)>,
    /// The host that may lead next, once it has this sequence.
    pub handover: Option<String>,
}

/// A host has everything up to this position and takes over.
#[derive(Debug, Serialize, Deserialize)]
pub struct Claim {
    pub name: String,
    pub term: i64,
    pub sequence: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Seen {
    pub name: String,
    pub role: store::Role,
    pub serving: bool,
    pub term: i64,
    pub sequence: i64,
    /// The newest of its terms, separated by commas.
    pub terms: String,
    /// Answer only when there is something new, or after some seconds.
    #[serde(default)]
    pub wait: bool,
}

impl Seen {
    pub fn recent(terms: &[(i64, i64)]) -> String {
        let last = terms.iter().rev().take(32).map(|t| t.0.to_string());
        last.collect::<Vec<_>>().join(",")
    }

    pub(super) fn related(&self, terms: &[(i64, i64)]) -> bool {
        let mut theirs = self.terms.split(',').filter_map(|t| t.parse().ok());
        theirs.any(|n: i64| terms.iter().any(|t| t.0 == n))
    }
}
