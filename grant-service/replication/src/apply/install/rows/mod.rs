use super::*;
use rusqlite::params_from_iter;
use skrynia_grant_database::tracking::Table;

mod write;
impl Install<'_> {
    pub(super) fn copy(&mut self, file: &mut File) -> Result<()> {
        // Deletions first: they free names and unique values for new rows.
        scan(file, |t, k, _, row| match row {
            None => self.remove(t, k),
            Some(_) => Ok(()),
        })?;
        scan(file, |t, k, s, row| {
            if let Some(row) = row {
                self.put(t, k, row)?;
            }
            s.map_or(Ok(()), |s| self.log(t, k, s))
        })?;
        Ok(())
    }

    pub(super) fn remove(&mut self, name: &str, key: &str) -> Result<()> {
        let t = table(name)?;
        if let Some(old) = read(self.tx, t, key)? {
            self.tx
                .prepare_cached(&format!("DELETE FROM {} WHERE {}", t.name, filter(t)))?
                .execute(params_from_iter(key_values(t, key)?))?;
            self.rows -= 1;
            self.link(t, &old)?;
            self.release(t, &old);
        }
        Ok(())
    }

    fn put(&mut self, name: &str, key: &str, row: &[Value]) -> Result<()> {
        let t = table(name)?;
        if row.len() != t.columns.len() {
            return Err("invalid row width".into());
        }
        let old = read(self.tx, t, key)?;
        if old.as_deref() == Some(row) {
            return Ok(());
        }
        self.write(t, row)?;
        self.link(t, row)?;
        self.keep(name, row)?;
        match old {
            None => self.rows += 1,
            Some(old) => self.release(t, &old),
        }
        Ok(())
    }
}
