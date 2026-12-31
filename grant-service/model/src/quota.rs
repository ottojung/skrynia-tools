use crate::{Error, Operation, Result, State, Usage, matches, subset, valid_scope};

impl State {
    pub(crate) fn usage(&self, id: &str, replacement: Option<(&str, u64)>) -> Result<Usage> {
        let g = self.grants.get(id).ok_or(Error::GrantMissing)?;
        let mut used = Usage::default();
        let add = |a: u64, b: u64| a.checked_add(b).ok_or(Error::InvalidState);
        for (key, o) in &self.objects {
            if matches(&g.locations, key) {
                let bytes = replacement
                    .filter(|(k, _)| *k == key)
                    .map_or(o.bytes, |(_, n)| n);
                used.bytes = add(used.bytes, add(bytes, 512)?)?;
                used.objects = add(used.objects, 1)?;
            }
        }
        if let Some((key, bytes)) = replacement
            && !self.objects.contains_key(key)
            && matches(&g.locations, key)
        {
            used.bytes = add(used.bytes, add(bytes, 512)?)?;
            used.objects = add(used.objects, 1)?;
        }
        let descendants = self.descendants(id)?;
        for child in &descendants {
            let extra = (child.credentials.len().saturating_sub(1) as u64)
                .checked_mul(128)
                .ok_or(Error::InvalidState)?;
            used.bytes = add(used.bytes, add(2048, extra)?)?;
        }
        for sponsor in self.subscriptions.values() {
            if descendants.iter().any(|g| g.id == *sponsor) {
                used.bytes = add(used.bytes, 4096)?;
                used.objects = add(used.objects, 1)?;
            }
        }
        Ok(used)
    }
    pub(crate) fn check_capacity(&self, id: &str, bytes: u64, count: u64) -> Result<()> {
        for g in self.ancestors(id)? {
            let used = self.usage(&g.id, None)?;
            if g.max_bytes
                .is_some_and(|max| used.bytes.saturating_add(bytes) > max)
                || g.max_objects
                    .is_some_and(|max| used.objects.saturating_add(count) > max)
            {
                return Err(Error::QuotaExceeded);
            }
        }
        Ok(())
    }
    pub(crate) fn check_write(&self, id: &str, key: &str, bytes: u64) -> Result<()> {
        for g in self.ancestors(id)? {
            let used = self.usage(&g.id, Some((key, bytes)))?;
            if g.max_bytes.is_some_and(|max| used.bytes > max)
                || g.max_objects.is_some_and(|max| used.objects > max)
            {
                return Err(Error::QuotaExceeded);
            }
        }
        Ok(())
    }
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
