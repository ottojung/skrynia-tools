use super::*;

/// A file and the row that names it.
pub(super) struct Named {
    pub row: String,
    pub file: Wanted,
}

impl Named {
    pub(super) fn error(&self, e: impl std::fmt::Display) -> Error {
        format!("{}, file {}: {e}", self.row, self.file.version).into()
    }
}

/// Files to fetch, a group at a time.
pub(super) struct Missing<'a, G> {
    pub conn: &'a Connection,
    pub versions: &'a Path,
    pub stage: &'a Path,
    pub at_once: usize,
    pub get: G,
    pub next: Vec<Named>,
    pub fetched: usize,
}

impl<G: Fn(&Wanted, &mut File) -> Result<()> + Sync> Missing<'_, G> {
    pub(super) fn names(&self, version: &str) -> bool {
        self.next.iter().any(|n| n.file.version == version)
    }

    pub(super) fn full(&self) -> bool {
        full(self.next.iter().map(|n| &n.file))
    }

    /// Fetch the group. Complete files are recorded also after a failure.
    pub(super) fn fetch(&mut self, done: &mut Verified) -> Result<()> {
        // Their names come first, so that no file is ever left unknown.
        let tx = self.conn.unchecked_transaction()?;
        for n in &self.next {
            let name = "INSERT INTO replication_files(version) VALUES(?1) ON CONFLICT DO NOTHING";
            tx.execute(name, [&n.file.version])?;
        }
        tx.commit()?;
        let (stage, versions, get) = (self.stage, self.versions, &self.get);
        let (complete, result) = each(&self.next, self.at_once, |n| {
            let path = versions.join(&n.file.version);
            download(stage, &path, |to| get(&n.file, to)).map_err(|e| n.error(e))
        });
        self.fetched += complete.len();
        for (i, n) in self.next.drain(..).enumerate() {
            if complete.contains(&i) {
                done.add(n.file)?;
            }
        }
        result
    }
}
