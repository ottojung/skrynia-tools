use super::*;

impl Install<'_> {
    /// Drop log records of changes that are being undone, or everything.
    pub(super) fn undo(&mut self, file: &mut File, header: &Header) -> Result<()> {
        if header.full {
            self.tx.execute("DELETE FROM change_log", [])?;
            self.changed = 0;
            return self.remove_absent(file);
        }
        if self.before.sequence > header.base {
            self.forget("DELETE FROM change_log WHERE sequence>?1", header.base)?;
        }
        Ok(())
    }

    /// Record the new position, and the leader's terms if they changed.
    pub(super) fn finish(&mut self, header: &Header) -> Result<()> {
        // Forget what the leader forgot, so the log stays bounded here too.
        let own = if header.full { 0 } else { self.before.pruned };
        let pruned = header.pruned.max(own);
        self.forget("DELETE FROM change_log WHERE sequence<=?1", pruned)?;
        self.tx.execute(
            "UPDATE replication_state SET sequence=?1,pruned=?2,changed=?3,rows=?4",
            params![header.to, pruned, self.changed, self.rows],
        )?;
        if header.term == self.before.term {
            return Ok(());
        }
        // A publish of this host's own terms is now the new leader's.
        self.tx
            .execute("UPDATE publication_pending SET revert=0", [])?;
        self.tx.execute("DELETE FROM replication_terms", [])?;
        for term in &header.terms {
            self.tx
                .execute("INSERT INTO replication_terms VALUES(?1,?2)", *term)?;
        }
        self.tx.execute(
            "UPDATE replication_host SET term=?1,handover=NULL",
            [header.term],
        )?;
        Ok(())
    }

    fn forget(&mut self, sql: &str, sequence: i64) -> Result<()> {
        self.changed -= self.tx.execute(sql, [sequence])? as i64;
        Ok(())
    }
}
