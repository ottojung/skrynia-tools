//! Convenience constructors on `Disk` for staged writes.
use super::{Disk, Staged};

impl Disk {
    pub fn create_staged(&self, path: &str) -> Result<Staged, i32> {
        Staged::create(path, self)
    }

    pub fn sync_parent(&self, path: &str) -> Result<(), i32> {
        super::tree::sync_parent_of(path)
    }

    pub fn write_atomic(&self, path: &str, data: &[u8]) -> Result<(), i32> {
        let (dir, _) = path.rsplit_once('/').ok_or(super::EINVAL)?;
        self.write_atomic_staged(path, dir, data)
    }
}
