//! Pure, transport-independent semantics of the pinned grant contract.
//! Persistence and the WASM entrypoint are separate; no runtime authority is
//! inferred from the client, and no object has a grant owner.
mod authority;
mod quota;
mod scope;
mod store;
mod types;

pub use scope::{matches, subset, valid_key, valid_scope};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub use types::*;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    grants: BTreeMap<String, Grant>,
    objects: BTreeMap<String, ObjectMeta>,
    // Parent directories are not objects and carry no quota cost. Retain
    // their existence after deletion, as the historical public filesystem does.
    directories: BTreeSet<String>,
    // Only sponsor IDs are used for accounting. The push service must update
    // this index in the same durable transaction as subscription records.
    subscriptions: BTreeMap<String, String>,
}

pub fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}

pub trait Random {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<()>;
}

impl State {
    pub fn startup(&mut self, random: &mut impl Random) -> Result<Option<IssuedGrant>> {
        self.validate()?;
        if !self.grants.is_empty() {
            return Ok(None);
        }
        if !self.subscriptions.is_empty() {
            return Err(Error::InvalidState);
        }
        let (id, token) = self.new_credential(random)?;
        let root = Grant {
            id: id.clone(),
            parent: None,
            locations: "*".into(),
            operations: Operation::ALL.to_vec(),
            max_bytes: None,
            max_objects: None,
            issuer_hash: digest(token.as_bytes()),
            root_issuer_token: Some(token.clone()),
            credentials: Vec::new(),
        };
        let result = root.issued(token);
        self.grants.insert(id, root);
        Ok(Some(result))
    }

    pub fn root_for_local_operator(&self) -> Option<(&str, &str)> {
        self.grants
            .values()
            .find(|g| g.parent.is_none())
            .and_then(|g| g.root_issuer_token.as_deref().map(|t| (g.id.as_str(), t)))
    }

    // No public protocol operation should expose the root issuer token or
    // this persisted state. These accessors exist for the storage adapter.
    pub fn object_metadata(&self) -> &BTreeMap<String, ObjectMeta> {
        &self.objects
    }
}
