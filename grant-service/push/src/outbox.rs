use crate::{Event, Pending, PushConfig, PushError, PushState};
use skrynia_grant_model::matches;

impl PushState {
    // Run on an uncommitted candidate; errors discard the entire candidate.
    pub fn enqueue(
        &mut self,
        key: &str,
        event: Event,
        config: &PushConfig,
    ) -> Result<(), PushError> {
        let ids: Vec<_> = self
            .subscriptions
            .values()
            .filter(|s| matches(&s.locations, key) && s.events.iter().any(|e| e == event.as_str()))
            .map(|s| s.id.clone())
            .collect();
        let needed = ids
            .iter()
            .filter(|id| !self.outbox.contains_key(*id))
            .count();
        if self.outbox.len().saturating_add(needed) > config.max_outbox {
            return Err(PushError::Named("outbox_full"));
        }
        if ids.is_empty() {
            return Ok(());
        }
        self.generation = self.generation.checked_add(1).ok_or(PushError::Internal)?;
        for id in ids {
            let pending = self.outbox.entry(id).or_insert(Pending {
                generation: 0,
                attempts: 0,
                next_at: 0,
            });
            pending.generation = self.generation;
        }
        Ok(())
    }
    pub fn reap_revoked(&mut self, ids: &[String]) -> Result<(), PushError> {
        for id in ids {
            self.outbox.remove(id);
            self.subscriptions.remove(id).ok_or(PushError::Internal)?;
        }
        Ok(())
    }
}
