use super::*;

mod remove;

impl PushState {
    pub fn update(
        &mut self,
        id: &str,
        cap: &str,
        endpoint: Option<String>,
        keys: Option<Keys>,
    ) -> Result<(), PushError> {
        let mut sub = self
            .subscriptions
            .get(id)
            .cloned()
            .ok_or(PushError::Named("not_found"))?;
        require_capability(&sub, cap)?;
        if endpoint.is_none() && keys.is_none() {
            return Err(PushError::Named("nothing_to_update"));
        }
        if let Some(endpoint) = endpoint {
            if parse_endpoint(&endpoint).is_none() {
                return Err(PushError::Named("invalid_subscription"));
            }
            if self.endpoint_in_use(&sub, &endpoint) {
                return Err(PushError::Named("endpoint_in_use"));
            }
            sub.endpoint = endpoint;
        }
        if let Some(keys) = keys {
            if !valid_keys(&keys) {
                return Err(PushError::Named("invalid_subscription"));
            }
            sub.keys = keys;
        }
        self.subscriptions.insert(id.into(), sub);
        Ok(())
    }

    fn endpoint_in_use(&self, sub: &Subscription, endpoint: &str) -> bool {
        self.subscriptions.values().any(|s| {
            s.id != sub.id
                && s.endpoint == endpoint
                && s.locations == sub.locations
                && same_events(&s.events, &sub.events)
        })
    }
}
