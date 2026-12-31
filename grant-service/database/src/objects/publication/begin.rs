use super::*;

/// Remember the last accepted publication, to return to it if this is refused.
/// The step returned holds the number of this attempt.
fn begin(p: &mut Plan, key: &str) -> usize {
    p.add(
        "INSERT INTO publication_pending(key,revert,prior_bytes,prior_sha256,prior_version)
        SELECT ?1,1,b.bytes,b.sha256,b.version FROM (SELECT 1) LEFT JOIN publications b ON b.key=?1
        WHERE true ON CONFLICT(key) DO UPDATE
        SET revert=1,attempt=random(),
            prior_bytes=iif(revert,prior_bytes,excluded.prior_bytes),
            prior_sha256=iif(revert,prior_sha256,excluded.prior_sha256),
            prior_version=iif(revert,prior_version,excluded.prior_version)",
        vec![cell(key)],
    );
    retire_unsettled(p, key);
    add_attempt(p, key)
}

impl<E: Executor> Metadata<E> {
    /// Answers the version to link, and the number of this attempt.
    pub fn begin_publish(&self, token: &str, key: &str, expected: &str) -> Result<(String, i64)> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Write);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        require_current(&mut p, key, Some(expected));
        require_free_name(&mut p, key);
        let step = begin(&mut p, key);
        p.change(
            "INSERT INTO publications SELECT key,bytes,sha256,version FROM objects WHERE key=?1
            ON CONFLICT(key) DO UPDATE SET bytes=excluded.bytes,sha256=excluded.sha256,version=excluded.version",
            vec![cell(key)],
            Error::Database,
        );
        let row = "SELECT version FROM publications WHERE key=?1";
        let version = p.add(row, vec![cell(key)]);
        let rows = p.run(&self.executor)?;
        let version = text(&one(&rows[version])?[0])?;
        Ok((version, attempt(&rows[step].rows)?.ok_or(Error::Database)?))
    }

    /// Withdrawal needs no private source and may be repeated.
    pub fn begin_unpublish(&self, token: &str, key: &str) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Write);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        begin(&mut p, key);
        p.add("DELETE FROM publications WHERE key=?1", vec![cell(key)]);
        p.run(&self.executor)?;
        Ok(())
    }
}
