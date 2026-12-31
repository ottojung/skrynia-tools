use super::*;

impl PushState {
    pub(super) fn add_subscription(
        &mut self,
        grants: &mut State,
        request: Registration<'_>,
        events: Vec<String>,
        random: &mut impl Random,
        config: &PushConfig,
    ) -> Result<SubscribeResult, PushError> {
        if self.subscriptions.len() >= config.max_subscriptions {
            return Err(PushError::Named("subscriptions_full"));
        }
        let token = request
            .token
            .ok_or(PushError::Named("grant_user_token_required"))?;
        let id = random_hex::<16>(random)?;
        let capability = random_hex::<32>(random)?;
        if self.subscriptions.contains_key(&id) {
            return Err(PushError::Internal);
        }
        let grant_id = grants.user_grant_id(token).map_err(map_grant)?;
        grants
            .sponsor_subscription(token, request.locations, &id)
            .map_err(map_grant)?;
        let sub = Subscription {
            id: id.clone(),
            grant_id,
            locations: request.locations.into(),
            events,
            endpoint: request.endpoint.into(),
            keys: request.keys,
            cap_hash: digest(capability.as_bytes()),
        };
        self.subscriptions.insert(id.clone(), sub);
        Ok(SubscribeResult {
            id,
            capability,
            deduped: false,
        })
    }
}
