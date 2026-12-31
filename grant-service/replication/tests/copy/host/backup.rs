use super::*;

fn duplicate(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap().map(|e| e.unwrap()) {
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            fs::create_dir(&to).unwrap();
            duplicate(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

impl Host {
    /// The same host with a copy of its whole storage tree.
    pub fn backup(&self) -> Self {
        let checkpoint = "PRAGMA wal_checkpoint(TRUNCATE)";
        self.conn().query_row(checkpoint, [], |_| Ok(())).unwrap();
        let dir = tempfile::tempdir().unwrap();
        duplicate(self.dir.path(), dir.path());
        Self::opened(&self.name, dir, &self.token)
    }
}
