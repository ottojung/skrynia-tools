use crate::{
    Keys, PushState, Subscription, normalize_events, parse_endpoint, same_events, valid_keys,
};
use serde::Serialize;
use skrynia_grant_model::{Error, Random, State, digest};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushError {
    Named(&'static str),
    Internal,
}
impl PushError {
    pub fn name(self) -> &'static str {
        match self {
            Self::Named(n) => n,
            Self::Internal => "internal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushConfig {
    pub max_subscriptions: usize,
    pub max_outbox: usize,
}
impl Default for PushConfig {
    fn default() -> Self {
        Self {
            max_subscriptions: 2000,
            max_outbox: 10000,
        }
    }
}
#[derive(Serialize)]
pub struct SubscribeResult {
    pub id: String,
    pub capability: String,
    pub deduped: bool,
}

fn random_hex<const N: usize>(r: &mut impl Random) -> Result<String, PushError> {
    let mut bytes = [0; N];
    r.fill(&mut bytes).map_err(|_| PushError::Internal)?;
    Ok(hex::encode(bytes))
}
fn require_capability(sub: &Subscription, cap: &str) -> Result<(), PushError> {
    if digest(cap.as_bytes()) != sub.cap_hash {
        return Err(PushError::Named("invalid_capability"));
    }
    Ok(())
}
fn map_grant(e: Error) -> PushError {
    PushError::Named(match e {
        Error::InvalidUserToken => "invalid_grant_user_token",
        Error::ForbiddenOperation => "grant_operation_forbidden",
        Error::OutsideScope => "location_not_authorized",
        Error::QuotaExceeded => "grant_quota_exceeded",
        _ => "internal",
    })
}

impl PushState {
    pub fn subscribe(
        &mut self,
        grants: &mut State,
        token: Option<&str>,
        locations: &str,
        events: Option<Vec<String>>,
        endpoint: &str,
        keys: Keys,
        capability: Option<&str>,
        random: &mut impl Random,
        config: &PushConfig,
    ) -> Result<SubscribeResult, PushError> {
        if !skrynia_grant_model::valid_scope(locations)
            || parse_endpoint(endpoint).is_none()
            || !valid_keys(&keys)
        {
            return Err(PushError::Named("invalid_subscription"));
        }
        let events = normalize_events(events).map_err(PushError::Named)?;
        if let Some(sub) = self.subscriptions.values_mut().find(|s| {
            s.endpoint == endpoint && s.locations == locations && same_events(&s.events, &events)
        }) {
            require_capability(
                sub,
                capability.ok_or(PushError::Named("capability_required"))?,
            )?;
            let capability = random_hex::<32>(random)?;
            sub.cap_hash = digest(capability.as_bytes());
            sub.keys = keys;
            return Ok(SubscribeResult {
                id: sub.id.clone(),
                capability,
                deduped: true,
            });
        }
        if self.subscriptions.len() >= config.max_subscriptions {
            return Err(PushError::Named("subscriptions_full"));
        }
        let token = token.ok_or(PushError::Named("grant_user_token_required"))?;
        let id = random_hex::<16>(random)?;
        let capability = random_hex::<32>(random)?;
        if self.subscriptions.contains_key(&id) {
            return Err(PushError::Internal);
        }
        let grant_id = grants.user_grant_id(token).map_err(map_grant)?;
        grants
            .sponsor_subscription(token, locations, &id)
            .map_err(map_grant)?;
        self.subscriptions.insert(
            id.clone(),
            Subscription {
                id: id.clone(),
                grant_id,
                locations: locations.into(),
                events,
                endpoint: endpoint.into(),
                keys,
                cap_hash: digest(capability.as_bytes()),
            },
        );
        Ok(SubscribeResult {
            id,
            capability,
            deduped: false,
        })
    }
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
            if self.subscriptions.values().any(|s| {
                s.id != id
                    && s.endpoint == endpoint
                    && s.locations == sub.locations
                    && same_events(&s.events, &sub.events)
            }) {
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
