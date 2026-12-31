use crate::{Error, Operation, Result, State, subset, valid_scope};

impl State {
    // Called only by the shared push implementation after it has validated
    // endpoint, event set, unique subscription identity and deduplication.
    pub fn sponsor_subscription(&mut self, token: &str, scope: &str, id: &str) -> Result<()> {
        let g = self.user(token)?;
        if !g.operations.contains(&Operation::Subscribe) {
            return Err(Error::ForbiddenOperation);
        }
        if !valid_scope(scope) {
            return Err(Error::InvalidLocations);
        }
        if !subset(scope, &g.locations) {
            return Err(Error::OutsideScope);
        }
        if self.subscriptions.contains_key(id) {
            return Err(Error::InvalidState);
        }
        self.check_capacity(&g.id, 4096, 1)?;
        self.subscriptions.insert(id.into(), g.id.clone());
        Ok(())
    }
    // This is an internal accounting hook, not an unauthenticated wire op.
    // Invoke only after the push service verifies the subscription capability.
    pub fn subscription_count(&self) -> usize {
        self.subscriptions.len()
    }

    pub fn valid_subscription(&self, id: &str, grant_id: &str, scope: &str) -> bool {
        self.subscriptions.get(id).is_some_and(|g| g == grant_id)
            && self.grants.get(grant_id).is_some_and(|g| {
                g.operations.contains(&Operation::Subscribe) && subset(scope, &g.locations)
            })
    }

    pub fn remove_subscription(&mut self, id: &str) -> Result<()> {
        self.subscriptions
            .remove(id)
            .map(|_| ())
            .ok_or(Error::InvalidState)
    }
}
