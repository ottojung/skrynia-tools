use super::*;

impl Install<'_> {
    pub(super) fn log(&mut self, name: &str, key: &str, sequence: i64) -> Result<()> {
        let existed = self
            .tx
            .prepare_cached("SELECT 1 FROM change_log WHERE tbl=?1 AND key=?2")?
            .exists([name, key])?;
        self.changed += i64::from(!existed);
        self.tx
            .prepare_cached(
                "INSERT INTO change_log VALUES(?1,?2,?3)
                ON CONFLICT(tbl,key) DO UPDATE SET sequence=excluded.sequence",
            )?
            .execute(params![name, key, sequence])?;
        Ok(())
    }
}
