use super::*;

mod new;

impl PushState {
    pub fn subscribe(
        &mut self,
        grants: &mut State,
        request: Registration<'_>,
        random: &mut impl Random,
        config: &PushConfig,
    ) -> Result<SubscribeResult, PushError> {
        if !skrynia_grant_model::valid_scope(request.locations)
            || parse_endpoint(request.endpoint).is_none()
            || !valid_keys(&request.keys)
        {
            return Err(PushError::Named("invalid_subscription"));
        }
        let events = normalize_events(request.events.clone()).map_err(PushError::Named)?;
        let Some(sub) = self.subscriptions.values_mut().find(|s| {
            s.endpoint == request.endpoint
                && s.locations == request.locations
                && same_events(&s.events, &events)
        }) else {
            return self.add_subscription(grants, request, events, random, config);
        };
        let old = request
            .capability
            .ok_or(PushError::Named("capability_required"))?;
        require_capability(sub, old)?;
        let capability = random_hex::<32>(random)?;
        sub.cap_hash = digest(capability.as_bytes());
        sub.keys = request.keys;
        Ok(SubscribeResult {
            id: sub.id.clone(),
            capability,
            deduped: true,
        })
    }
}
