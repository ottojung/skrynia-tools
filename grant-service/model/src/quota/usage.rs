use crate::{Error, Result, State, Usage, matches};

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
}
