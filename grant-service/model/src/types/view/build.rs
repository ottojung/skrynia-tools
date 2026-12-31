use super::{GrantView, IssuedGrant, Usage};
use crate::Grant;

impl Grant {
    pub fn issued(&self, token: String) -> IssuedGrant {
        IssuedGrant {
            id: self.id.clone(),
            issuer_token: token,
            locations: self.locations.clone(),
            operations: self.operations.clone(),
            max_bytes: self.max_bytes,
            max_objects: self.max_objects,
        }
    }

    pub fn view(&self, usage: Usage) -> GrantView {
        GrantView {
            id: self.id.clone(),
            parent: self.parent.clone(),
            locations: self.locations.clone(),
            operations: self.operations.clone(),
            max_bytes: self.max_bytes,
            max_objects: self.max_objects,
            user_count: self.credentials.len(),
            usage,
        }
    }
}
