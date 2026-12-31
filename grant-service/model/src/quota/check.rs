use crate::{Error, Result, State};

impl State {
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
}
