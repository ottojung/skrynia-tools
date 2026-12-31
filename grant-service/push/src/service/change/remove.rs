use super::*;

impl PushState {
    pub fn unsubscribe(
        &mut self,
        grants: &mut State,
        id: &str,
        cap: &str,
    ) -> Result<(), PushError> {
        let sub = self
            .subscriptions
            .get(id)
            .ok_or(PushError::Named("not_found"))?;
        require_capability(sub, cap)?;
        grants.remove_subscription(id).map_err(map_grant)?;
        self.reap_revoked(&[id.into()])
    }
}
