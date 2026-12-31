use super::*;
use skrynia_grant_database::tracking::TABLES;

impl Install<'_> {
    /// Remove every row a full batch does not contain.
    pub(super) fn remove_absent(&mut self, file: &mut File) -> Result<()> {
        // Only push_config is there from the beginning.
        if self.rows <= 1 {
            return Ok(());
        }
        let mut add = self
            .tx
            .prepare("INSERT INTO replication_seen VALUES(?1,?2)")?;
        scan(file, |t, k, _, _| {
            add.execute([t, k])?;
            Ok(())
        })?;
        drop(add);
        for t in TABLES {
            let key = format!("json_array({})", t.key.join(","));
            let absent: Vec<String> = self
            .tx
            .prepare(&format!(
                "SELECT {key} FROM {} WHERE NOT EXISTS(SELECT 1 FROM replication_seen WHERE tbl=?1 AND key={key})",
                t.name
            ))?
            .query_map([t.name], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
            for k in absent {
                self.remove(t.name, &k)?;
            }
        }
        self.tx.execute("DELETE FROM replication_seen", [])?;
        Ok(())
    }
}
