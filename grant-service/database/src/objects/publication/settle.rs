use super::*;

const SETTLED: &str = "(SELECT version FROM publications WHERE key=?1) IS ?2
                AND (SELECT attempt FROM publication_pending WHERE key=?1)=?3";
impl<E: Executor> Metadata<E> {
    /// The public link is known to match this version (or to be absent).
    /// The answer is false if the row names another version by now, or if a
    /// newer request for the key is pending: if that one is refused, the key
    /// returns to what was settled before both.
    pub fn settle_publication(
        &self,
        key: &str,
        version: Option<&str>,
        attempt: i64,
    ) -> Result<bool> {
        let mut p = Plan::new(Mode::Write);
        let v = version.map_or(Cell::Null, cell);
        // The prior version is released by moving it out of the pending row.
        p.add(
            &format!(
                "INSERT INTO retired_versions(version,sequence) SELECT n.prior_version,(SELECT sequence FROM replication_state) FROM publication_pending n
                WHERE n.key=?1 AND n.prior_version IS NOT NULL AND {SETTLED}
                AND NOT EXISTS(SELECT 1 FROM objects WHERE version=n.prior_version)
                AND NOT EXISTS(SELECT 1 FROM publications WHERE version=n.prior_version)
                AND NOT EXISTS(SELECT 1 FROM publication_pending WHERE prior_version=n.prior_version AND key<>?1)
                ON CONFLICT(version) DO NOTHING"
            ),
            vec![cell(key), v.clone(), Cell::Integer(attempt)],
        );
        p.add(
            &format!("DELETE FROM publication_pending WHERE key=?1 AND {SETTLED}"),
            vec![cell(key), v.clone(), Cell::Integer(attempt)],
        );
        let step = p.add(
            "SELECT 1 WHERE EXISTS(SELECT 1 FROM publication_pending WHERE key=?1)
            OR (SELECT version FROM publications WHERE key=?1) IS NOT ?2",
            vec![cell(key), v],
        );
        Ok(p.run(&self.executor)?[step].rows.is_empty())
    }
}
