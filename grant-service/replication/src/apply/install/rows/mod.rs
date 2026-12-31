use super::*;
use rusqlite::params_from_iter;
use skrynia_grant_database::tracking::Table;

mod write;
impl Install<'_> {
    pub(super) fn copy(&mut self, file: &mut File) -> Result<()> {
        // Every old row first: unique values may move between the new ones.
        scan(file, |t, k, _, row| {
            let old = read(self.tx, table(t)?, k)?;
            if old.as_deref() != row {
                self.remove(t, k)?;
            }
            Ok(())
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
        if read(self.tx, t, key)?.is_some() {
            return Ok(());
        }
        self.write(t, row)?;
        self.rows += 1;
        self.link(t, row)?;
        self.keep(name, row)
    }
}
