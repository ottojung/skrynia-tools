//! Pure, transport-independent semantics of the pinned grant contract.
//! Persistence and the WASM entrypoint are separate; no runtime authority is
//! inferred from the client, and no object has a grant owner.
mod authority;
mod names;
mod quota;
mod root;
mod scope;
mod store;
mod types;
mod validate;

pub(crate) use authority::{finite_limits, unique_ops};
pub(crate) use names::{hash, identifier};
pub use scope::{matches, subset, valid_key, valid_scope};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) use store::parents;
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
