use crate::{Error, Grant, IssuedGrant, ObjectMeta, Operation, Random, Result, State, digest};
use std::collections::BTreeMap;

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
