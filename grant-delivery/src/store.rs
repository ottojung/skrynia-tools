//! Receipt directory: exclusive sender lock, strict listing and atomic
//! receipt publication.
use crate::receipt::{Receipt, name, parse};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

fn io(_: std::io::Error) -> webpush_sender::Error {
    webpush_sender::Error::Config("grant-receipt-io")
}
fn sync_dir(dir: &Path) -> webpush_sender::Result<()> {
    File::open(dir).and_then(|f| f.sync_all()).map_err(io)
}

/// One sender per receipt directory. The guest does not share this lock; the
/// receipt protocol is what coordinates the two writers.
pub struct Lock {
    _file: File,
}
impl Lock {
    pub fn acquire(dir: &Path) -> webpush_sender::Result<Self> {
        fs::create_dir_all(dir).map_err(io)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(dir.join("sender.lock"))
            .map_err(io)?;
        if !file.metadata().map_err(io)?.is_file() {
            return Err(webpush_sender::Error::Config("grant-lock-not-file"));
        }
        file.try_lock()
            .map_err(|_| webpush_sender::Error::Config("grant-lock-held"))?;
        Ok(Self { _file: file })
    }
}

pub struct ReceiptStore {
    dir: PathBuf,
}
impl ReceiptStore {
    pub fn open(dir: PathBuf) -> webpush_sender::Result<Self> {
        fs::create_dir_all(&dir).map_err(io)?;
        Ok(Self { dir })
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    /// Sorted complete receipts. A file that vanishes under concurrent guest
    /// cleanup is skipped, not an error.
    pub fn list(&self) -> webpush_sender::Result<Vec<(PathBuf, Receipt)>> {
        let mut out = Vec::new();
        for item in fs::read_dir(&self.dir).map_err(io)? {
            let path = item.map_err(io)?.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') && name.ends_with(".tmp") {
                // Stale sender temp file; safe to remove under sender lock.
                let _ = fs::remove_file(&path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => return Err(webpush_sender::Error::Wire("grant-receipt-file")),
            };
            let receipt = parse(&bytes)?;
            if name != crate::receipt::name(&receipt) {
                return Err(webpush_sender::Error::Wire("grant-receipt-name"));
            }
            out.push((path, receipt));
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(out)
    }
}

/// Private temp file, fsync, rename, directory fsync. Never a direct final
/// create, so a reader cannot observe a partial receipt. A crashed temp file
/// is removed before the next attempt so it cannot block future sends.
pub fn write_receipt(dir: &Path, receipt: &Receipt) -> webpush_sender::Result<()> {
    let final_path = dir.join(name(receipt));
    if final_path.exists() {
        return Ok(());
    }
    let tmp = dir.join(format!(".{}.tmp", std::process::id()));
    match fs::remove_file(&tmp) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(io(e)),
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(io)?;
    let bytes =
        serde_json::to_vec(receipt).map_err(|_| webpush_sender::Error::Wire("grant-receipt"))?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(io)?;
    drop(file);
    match fs::rename(&tmp, &final_path) {
        Ok(()) => sync_dir(dir),
        Err(_) => {
            let _ = fs::remove_file(&tmp);
            Err(webpush_sender::Error::Config("grant-receipt-write"))
        }
    }
}
