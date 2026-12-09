use super::{disk_atom, disk_ls, disk_read, disk_rm};
pub struct CbDisk;
impl crate::cap::Disk for CbDisk {
    type Err = i32;
    fn read_all(&self, path: &str) -> Result<Option<Vec<u8>>, i32> {
        disk_read::read_all(path)
    }
    fn write_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), i32> {
        disk_atom::write_atomic(path, bytes)
    }
    fn remove(&self, path: &str) -> Result<(), i32> {
        disk_rm::remove(path)
    }
    fn list(&self, dir: &str) -> Result<Vec<String>, i32> {
        disk_ls::list(dir)
    }
}

impl CbDisk {
    /// Atomic replacement from a separate private staging directory on the
    /// same filesystem. Both rename parents are synced before acknowledgement.
    pub fn write_atomic_staged(&self, path: &str, staging: &str, bytes: &[u8]) -> Result<(), i32> {
        disk_atom::write_atomic_in(path, staging, bytes)
    }

    /// Recoverable deletion: even an already-absent entry needs its parent
    /// synced before a durable transaction can forget the deletion intent.
    pub fn remove_if_exists(&self, path: &str) -> Result<(), i32> {
        match disk_rm::remove(path) {
            Err(-8) => {
                let (dir, _) = path.rsplit_once('/').ok_or(-3)?;
                disk_rm::sync_dir(dir)
            }
            other => other,
        }
    }
}
