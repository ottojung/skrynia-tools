use super::*;

impl Upload<'_> {
    /// This is only called before the final transaction or after a definitive
    /// rejection. Unknown commit outcomes must never unlink their file.
    pub(super) fn discard(&self, version: &str) -> Result<(), i32> {
        let p = path(version);
        self.db.abandon_version(version).map_err(|_| EIO)?;
        self.disk.remove_if_exists(&p)?;
        self.disk.sync_parent(&p)?;
        self.db.acknowledge_retired(version).map_err(|_| EIO)
    }
}
