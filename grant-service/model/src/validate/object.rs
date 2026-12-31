use super::*;

impl State {
    pub(super) fn validate_objects(&self) -> Result<()> {
        for d in &self.directories {
            ensure(valid_key(d) && !self.objects.contains_key(d))?;
            ensure(parents(d).all(|p| self.directories.contains(p)))?;
        }
        for (k, o) in &self.objects {
            ensure(valid_key(k) && hash(&o.sha256))?;
            ensure(parents(k).all(|p| self.directories.contains(p)))?;
        }
        Ok(())
    }
}
