use crate::{PushError, PushState, normalize_events, parse_endpoint, valid_keys};
use skrynia_grant_model::{Random, State};
use std::collections::BTreeSet;

fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
impl PushState {
    pub fn startup(&mut self, random: &mut impl Random) -> Result<bool, PushError> {
        if self.vapid.is_some() {
            return Ok(false);
        }
        self.vapid = Some(crate::Vapid::generate(random)?);
        Ok(true)
    }
    pub fn validate(&self, grants: &State) -> Result<(), PushError> {
        if self.config.max_subscriptions == 0
            || self.config.max_subscriptions > 1_000_000
            || self.config.max_outbox == 0
            || self.config.max_outbox > 1_000_000
        {
            return Err(PushError::Internal);
        }
        if !self.vapid.as_ref().is_some_and(|v| v.validate())
            || self.subscriptions.len() != grants.subscription_count()
        {
            return Err(PushError::Internal);
        }
        let mut unique = BTreeSet::new();
        for (id, s) in &self.subscriptions {
            let mut events = s.events.clone();
            events.sort();
            if id != &s.id
                || !hex(id, 32)
                || !hex(&s.cap_hash, 64)
                || !grants.valid_subscription(id, &s.grant_id, &s.locations)
                || normalize_events(Some(s.events.clone())).is_err()
                || parse_endpoint(&s.endpoint).is_none()
                || !valid_keys(&s.keys)
                || !unique.insert((&s.endpoint, &s.locations, events))
            {
                return Err(PushError::Internal);
            }
        }
        if self.outbox.iter().any(|(id, p)| {
            !self.subscriptions.contains_key(id)
                || p.generation == 0
                || p.generation > self.generation
        }) {
            return Err(PushError::Internal);
        }
        Ok(())
    }
}
