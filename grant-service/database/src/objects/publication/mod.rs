use super::*;

#[cfg(target_arch = "wasm32")]
mod guest;
impl<E: Executor> Metadata<E> {
    /// Read-only selection of the explicitly authorized immutable version.
    /// The publication adapter still needs same-key synchronization around
    /// its external effect; selection alone does not publish anything.
    pub fn select_publication(
        &self,
        token: &str,
        key: &str,
        expected: &str,
    ) -> Result<ObjectVersion> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        require_current(&mut p, key, Some(expected));
        let i = p.add(
            "SELECT bytes,sha256,version FROM objects WHERE key=?1",
            vec![cell(key)],
        );
        let r = p.run(&self.executor)?;
        let row = one(&r[i])?;
        read_row(row)
    }

    pub fn authorize_unpublish(&self, token: &str, key: &str) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        p.run(&self.executor)?;
        Ok(())
    }
}
