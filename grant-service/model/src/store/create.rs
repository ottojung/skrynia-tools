use super::*;

impl State {
    // The durable adapter serializes the check and persistence of both this
    // metadata and the supplied object bytes. A failed write must not commit
    // the candidate metadata.
    pub fn create(&mut self, token: &str, key: &str, bytes: &[u8]) -> Result<ObjectMeta> {
        self.create_meta(
            token,
            key,
            ObjectMeta {
                bytes: bytes.len() as u64,
                sha256: digest(bytes),
            },
        )
    }

    /// Create from already staged bytes. The adapter must have written and
    /// synced exactly these bytes before committing this metadata.
    pub fn create_meta(&mut self, token: &str, key: &str, meta: ObjectMeta) -> Result<ObjectMeta> {
        if !valid_key(key) {
            return Err(Error::InvalidKey);
        }
        let g = self.authorize(token, Operation::Create, key)?;
        if self.objects.contains_key(key) {
            return Err(Error::ObjectExists);
        }
        if self.directories.contains(key) || parents(key).any(|p| self.objects.contains_key(p)) {
            return Err(Error::PathConflict);
        }
        let meta = checked(meta)?;
        self.check_write(&g.id, key, meta.bytes)?;
        self.directories.extend(parents(key).map(str::to_owned));
        self.objects.insert(key.into(), meta.clone());
        Ok(meta)
    }
}
