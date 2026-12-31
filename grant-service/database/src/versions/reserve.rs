use super::*;

impl<E: Executor> Metadata<E> {
    /// Reserve an immutable name before creating its file. The database
    /// namespace and strictly increasing counter prevent delayed collectors
    /// or readers from ever acting on a reused name.
    pub fn reserve_version(&self, now: u64) -> Result<String> {
        let mut p = Plan::new(Mode::Write);
        p.require(
            "SELECT 1 FROM staging_budget WHERE singleton=1 AND uploads<max_uploads",
            vec![],
            Error::Busy,
        );
        p.change(
            "UPDATE version_sequence SET counter=counter+1 WHERE singleton=1",
            vec![],
            Error::Database,
        );
        p.change(
            "INSERT INTO staged_versions(version,lease_until) SELECT namespace||printf('%016x',counter),?1 FROM version_sequence WHERE singleton=1",
            vec![lease(now)?],
            Error::Database,
        );
        let i = p.add(
            "SELECT namespace||printf('%016x',counter) FROM version_sequence WHERE singleton=1",
            vec![],
        );
        let r = p.run(&self.executor)?;
        let row = one(&r[i])?;
        version_row(row)
    }
}
