use super::*;

impl Install<'_> {
    pub(super) fn write(&self, t: &Table, row: &[Value]) -> Result<()> {
        let slots: Vec<_> = (1..=row.len()).map(|n| format!("?{n}")).collect();
        let values = row.iter().map(sql).collect::<Result<Vec<_>>>()?;
        // A unique value may move between two rows of one batch.
        let statement = format!(
            "INSERT OR REPLACE INTO {}({}) VALUES({})",
            t.name,
            t.columns.join(","),
            slots.join(",")
        );
        self.tx
            .prepare_cached(&statement)?
            .execute(params_from_iter(values))?;
        Ok(())
    }

    pub(super) fn link(&self, t: &Table, row: &[Value]) -> Result<()> {
        if t.name == "publications" {
            self.tx
                .prepare_cached(
                    "INSERT INTO publication_pending(key,revert) VALUES(?1,0) ON CONFLICT(key) DO UPDATE SET revert=0",
                )?
                .execute([row[0].as_str().ok_or("invalid publication")?])?;
        }
        Ok(())
    }
}
