use crate::{PushError, PushState, Subscription, normalize_events, parse_endpoint, valid_keys};
use skrynia_grant_model::{Random, State};
use std::collections::BTreeSet;

pub(crate) fn lower_hex(s: &str, n: usize) -> bool {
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
        let bounded = |n: usize| (1..=1_000_000).contains(&n);
        let mut unique = BTreeSet::new();
        let valid = bounded(self.config.max_subscriptions)
            && bounded(self.config.max_outbox)
            && self.vapid.as_ref().is_some_and(|v| v.validate())
            && self.subscriptions.len() == grants.subscription_count()
            && self.subscriptions.iter().all(|(id, s)| {
                let mut events = s.events.clone();
                events.sort();
                id == &s.id
                    && valid_subscription(s, grants)
                    && unique.insert((&s.endpoint, &s.locations, events))
            })
            && self.outbox.iter().all(|(id, p)| {
                self.subscriptions.contains_key(id) && (1..=self.generation).contains(&p.generation)
            });
        if valid {
            Ok(())
        } else {
            Err(PushError::Internal)
        }
    }
}

fn valid_subscription(s: &Subscription, grants: &State) -> bool {
    lower_hex(&s.id, 32)
        && lower_hex(&s.cap_hash, 64)
        && grants.valid_subscription(&s.id, &s.grant_id, &s.locations)
        && normalize_events(Some(s.events.clone())).is_ok()
        && parse_endpoint(&s.endpoint).is_some()
        && valid_keys(&s.keys)
}
