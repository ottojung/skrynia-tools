use super::*;

/// Files and bytes that an interruption may cause to be read again.
const FILES: usize = 64;
const BYTES: u64 = 64 << 20;

/// Enough for one group.
pub(super) fn full<'a>(files: impl Iterator<Item = &'a Wanted>) -> bool {
    let (count, bytes) = files.fold((0, 0), |(n, b), w| (n + 1, b + w.bytes));
    count >= FILES || bytes >= BYTES
}

/// Complete files not yet recorded as such.
pub(super) struct Verified<'a> {
    conn: &'a Connection,
    versions: &'a Path,
    files: Vec<Wanted>,
}

impl<'a> Verified<'a> {
    pub(super) fn new(conn: &'a Connection, versions: &'a Path) -> Self {
        Self {
            conn,
            versions,
            files: vec![],
        }
    }

    pub(super) fn add(&mut self, w: Wanted) -> Result<()> {
        self.files.push(w);
        if full(self.files.iter()) {
            self.record()?;
        }
        Ok(())
    }

    /// Their names are on disk before the record says so.
    pub(super) fn record(&mut self) -> Result<()> {
        if self.files.is_empty() {
            return Ok(());
        }
        File::open(self.versions)?.sync_all()?;
        let tx = self.conn.unchecked_transaction()?;
        for w in self.files.drain(..) {
            tx.execute(
                "INSERT INTO replication_files VALUES(?1,?2)
                ON CONFLICT(version) DO UPDATE SET sha256=excluded.sha256",
                [&w.version, &w.sha256],
            )?;
        }
        Ok(tx.commit()?)
    }
}
