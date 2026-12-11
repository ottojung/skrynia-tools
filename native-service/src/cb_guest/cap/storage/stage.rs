//! Bounded-memory staged object files for the ordinary grant service.
//!
//! The caller writes a private staging file in chunks, syncs it, and only
//! then renames it to the public path. A crash may leave an unreferenced
//! staging file; startup cleanup removes those, never a referenced one.

use super::disk_read::close;
use super::disk_rm::publish_staged;
use super::disk_write::{mkdir_p, open_write, sync, write_raw};

pub struct StagedFile {
    fd: i32,
    path: String,
}
impl StagedFile {
    /// Create or truncate a private staging file.
    pub fn create(path: &str) -> Result<Self, i32> {
        if let Some((dir, _)) = path.rsplit_once('/') {
            mkdir_p(dir)?;
        }
        let fd = open_write(path)?;
        Ok(Self {
            fd,
            path: path.into(),
        })
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    /// Append one bounded chunk. No implicit sync: the caller decides when
    /// the complete staged value is durable.
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), i32> {
        write_raw(self.fd, bytes)
    }
    pub fn sync(&mut self) -> Result<(), i32> {
        sync(self.fd)
    }
    /// Close after a successful sync. A failed close is a real failure.
    pub fn close(&mut self) -> Result<(), i32> {
        if self.fd < 0 {
            return Ok(());
        }
        let fd = self.fd;
        self.fd = -1;
        close(fd)
    }
}
/// Publish a fully synced staged file. The destination parent is created and
/// synced; a rejected rename leaves no public partial value.
impl StagedFile {
    pub fn publish(staged: &str, path: &str) -> Result<(), i32> {
        let (dir, _) = path.rsplit_once('/').ok_or(-3)?;
        mkdir_p(dir)?;
        publish_staged(staged, path, dir)
    }
    /// Make a file's directory entry durable before a journal references it.
    pub fn sync_parent(path: &str) -> Result<(), i32> {
        let (dir, _) = path.rsplit_once('/').ok_or(-3)?;
        super::disk_rm::sync_dir(dir)
    }
}
