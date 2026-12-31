use super::*;

impl<E: Executor> Metadata<E> {
    /// Atomically turn an abandoned staging row into reclamation work.
    /// Idempotent if already expired, reclaimed or committed.
    pub fn abandon_version(&self, version: &str) -> Result<()> {
        if !identifier(version) {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Write);
        p.add(
            "INSERT INTO retired_versions(version,staging_bytes) SELECT version,reserved_bytes FROM staged_versions WHERE version=?1",
            vec![cell(version)],
        );
        p.add(
            "DELETE FROM staged_versions WHERE version=?1",
            vec![cell(version)],
        );
        p.run(&self.executor)?;
        Ok(())
    }

    /// Move a bounded set of expired stages into the retired queue. A
    /// concurrent upload either commits first or loses its staging row;
    /// it can never publish a version whose reservation was reclaimed. On a
    /// restored host, a copied row may already name a version staged here.
    pub fn expire_versions(&self, now: u64, batch: usize) -> Result<()> {
        let params = vec![
            Cell::Integer(i64::try_from(now).map_err(|_| Error::Database)?),
            limit(batch)?,
        ];
        const SELECT: &str = "SELECT version FROM staged_versions WHERE lease_until<=?1 ORDER BY lease_until,version LIMIT ?2";
        let mut p = Plan::new(Mode::Write);
        p.add(
            &format!("INSERT INTO retired_versions(version,staging_bytes) SELECT version,reserved_bytes FROM staged_versions s WHERE version IN ({SELECT})
                AND NOT EXISTS(SELECT 1 FROM objects WHERE version=s.version)
                AND NOT EXISTS(SELECT 1 FROM publications WHERE version=s.version)
                ON CONFLICT(version) DO NOTHING"),
            params.clone(),
        );
        p.add(
            &format!("DELETE FROM staged_versions WHERE version IN ({SELECT})"),
            params,
        );
        p.run(&self.executor)?;
        Ok(())
    }
}
