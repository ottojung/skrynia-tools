use super::*;

impl State {
    pub fn modify(
        &mut self,
        token: &str,
        key: &str,
        expected: Option<&str>,
        bytes: &[u8],
    ) -> Result<ObjectMeta> {
        self.modify_meta(
            token,
            key,
            expected,
            ObjectMeta {
                bytes: bytes.len() as u64,
                sha256: digest(bytes),
            },
        )
    }

    /// Replace with already staged bytes. The precondition is still checked
    /// against the authoritative current metadata.
    pub fn modify_meta(
        &mut self,
        token: &str,
        key: &str,
        expected: Option<&str>,
        meta: ObjectMeta,
    ) -> Result<ObjectMeta> {
        if !valid_key(key) {
            return Err(Error::InvalidKey);
        }
        let g = self.authorize(token, Operation::Modify, key)?;
        self.check_precondition(key, expected)?;
        let meta = checked(meta)?;
        self.check_write(&g.id, key, meta.bytes)?;
        self.objects.insert(key.into(), meta.clone());
        Ok(meta)
    }
}
