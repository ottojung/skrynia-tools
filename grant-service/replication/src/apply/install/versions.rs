use super::*;
use skrynia_grant_database::tracking::Table;

impl Install<'_> {
    pub(super) fn release(&mut self, t: &Table, old: &[Value]) {
        if matches!(t.name, "objects" | "publications") {
            let version = old.get(3).and_then(|v| v.as_str());
            self.released.extend(version.map(String::from));
        }
    }

    /// A version that a row names again must not be deleted.
    pub(super) fn keep(&self, name: &str, row: &[Value]) -> Result<()> {
        if let Some(w) = wanted(name, row)? {
            self.tx
                .prepare_cached("DELETE FROM retired_versions WHERE version=?1")?
                .execute([w.version])?;
        }
        Ok(())
    }

    /// Files that no row names any more, including fetched ones that a newer
    /// batch no longer needed.
    pub(super) fn retire(&mut self) -> Result<()> {
        let mut s = self.tx.prepare("SELECT version FROM replication_files")?;
        let fetched = s.query_map([], |r| r.get(0))?;
        for v in fetched {
            self.released.push(v?);
        }
        self.tx.execute("DELETE FROM replication_files", [])?;
        let mut s = self.tx.prepare_cached(
            "INSERT INTO retired_versions(version) SELECT ?1
            WHERE NOT EXISTS(SELECT 1 FROM objects WHERE version=?1)
            AND NOT EXISTS(SELECT 1 FROM publications WHERE version=?1)
            ON CONFLICT(version) DO NOTHING",
        )?;
        for v in &self.released {
            s.execute([v])?;
        }
        Ok(())
    }
}
