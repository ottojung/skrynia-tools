use super::*;

impl<E: Executor> Metadata<E> {
    pub fn delete(&self, token: &str, key: &str, expected: Option<&str>) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Write);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Delete);
        require_current(&mut p, key, expected);
        p.change(
            "DELETE FROM objects WHERE key=?1",
            vec![cell(key)],
            D::ObjectMissing,
        );
        enqueue(&mut p, key, 4);
        p.run(&self.executor)?;
        Ok(())
    }
}
