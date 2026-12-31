use super::*;

impl<E: Executor> Metadata<E> {
    pub fn retired_versions(&self, batch: usize) -> Result<Vec<String>> {
        self.retired_before(batch, None)
    }

    /// Retired files that no checkpoint from this sequence on can name, and
    /// abandoned uploads, which no checkpoint ever names. Those have sequence 0.
    pub fn retired_before(&self, batch: usize, hold: Option<i64>) -> Result<Vec<String>> {
        let mut p = Plan::new(Mode::Read);
        p.output_capacity(128 * 1024);
        p.add(
            "SELECT version FROM retired_versions WHERE sequence<?2 ORDER BY sequence LIMIT ?1",
            vec![
                limit(batch)?,
                Cell::Integer(hold.unwrap_or(i64::MAX).max(1)),
            ],
        );
        let r = p.run(&self.executor)?;
        r[0].rows.iter().map(|row| version_row(row)).collect()
    }

    /// Call only after unlink and directory sync. Old names are never
    /// allocated again, so delayed/repeated collectors are harmless.
    pub fn acknowledge_retired(&self, version: &str) -> Result<()> {
        self.acknowledge_retired_batch(&[version.to_owned()])
    }

    pub fn acknowledge_retired_batch(&self, versions: &[String]) -> Result<()> {
        if versions.is_empty() {
            return Ok(());
        }
        limit(versions.len())?;
        if versions.iter().any(|v| !identifier(v)) {
            return Err(Error::Database);
        }
        let slots = (1..=versions.len())
            .map(|n| format!("?{n}"))
            .collect::<Vec<_>>()
            .join(",");
        let mut p = Plan::new(Mode::Write);
        p.add(
            &format!("DELETE FROM retired_versions WHERE version IN ({slots})"),
            versions.iter().map(cell).collect(),
        );
        p.run(&self.executor)?;
        Ok(())
    }
}
