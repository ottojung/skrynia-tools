use super::*;

impl<E: Executor> Metadata<E> {
    /// Reject already unauthorized or impossible uploads before staging bytes.
    /// This read-only check reserves nothing: the final write transaction
    /// must repeat all authority, precondition and quota checks.
    pub fn preflight_upload(
        &self,
        token: &str,
        key: &str,
        modify: Option<Option<&str>>,
    ) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Read);
        match modify {
            None => {
                require_key(&mut p, &token, key, Operation::Create);
                require_create_target(&mut p, key);
                capacity_user(&mut p, &token, 512, 1);
            }
            Some(expected) => {
                require_key(&mut p, &token, key, Operation::Modify);
                require_current(&mut p, key, expected);
            }
        }
        p.run(&self.executor)?;
        Ok(())
    }
}
