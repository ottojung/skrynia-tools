//! Trusted local version collector. All names come from the database or a
//! bounded directory scan verified against it. Never follow symlinks.
use crate::{Error, Executor, Metadata};
use std::{
    fs::{self, File, ReadDir},
    io,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum Failure {
    Metadata(Error),
    Io(io::Error),
}
impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Self::Metadata(e)
    }
}
impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub retired: usize,
    pub scanned: usize,
    pub orphans: usize,
}
pub struct Reclaimer<E> {
    metadata: Metadata<E>,
    dir: PathBuf,
    scan: Option<ReadDir>,
}

fn remove_regular(dir: &Path, name: &str) -> io::Result<bool> {
    let path = dir.join(name);
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_file() => match fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        },
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "nonregular version file",
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

impl<E: Executor> Reclaimer<E> {
    pub fn new(metadata: Metadata<E>, dir: PathBuf) -> Result<Self, Failure> {
        // Fail closed on a wrong database schema or invalid root before any
        // unlink. The operator supplies the private version directory.
        metadata.retired_versions(1)?;
        if !fs::symlink_metadata(&dir)?.file_type().is_dir() {
            return Err(
                io::Error::new(io::ErrorKind::InvalidInput, "invalid version directory").into(),
            );
        }
        Ok(Self {
            metadata,
            dir,
            scan: None,
        })
    }

    /// Each tick expires, retires and scans at most batch names in each
    /// phase. A directory iterator is retained between ticks; repeatedly
    /// scanning only the first page would starve later orphans.
    pub fn tick(&mut self, now: u64, batch: usize) -> Result<Report, Failure> {
        self.metadata.expire_versions(now, batch)?;
        let retired = self.metadata.retired_versions(batch)?;
        for name in &retired {
            remove_regular(&self.dir, name)?;
        }
        if !retired.is_empty() {
            // Even an already-missing name must be covered by directory
            // sync before forgetting the retirement record.
            File::open(&self.dir)?.sync_all()?;
            self.metadata.acknowledge_retired_batch(&retired)?;
        }

        let mut scan = match self.scan.take() {
            Some(scan) => scan,
            None => fs::read_dir(&self.dir)?,
        };
        let mut candidates = Vec::new();
        let mut scanned = 0;
        let mut ended = false;
        for _ in 0..batch {
            let Some(entry) = scan.next() else {
                ended = true;
                break;
            };
            let entry = entry?;
            scanned += 1;
            if let Ok(name) = entry.file_name().into_string() {
                candidates.push(name);
            }
        }
        if !ended {
            self.scan = Some(scan);
        }
        let orphans = self.metadata.orphan_versions(&candidates)?;
        let mut removed = 0;
        for name in &orphans {
            // Names proved unreferenced cannot become live later because
            // allocation is monotonic. A racing late creator is fenced.
            removed += usize::from(remove_regular(&self.dir, name)?);
        }
        if removed != 0 {
            File::open(&self.dir)?.sync_all()?;
        }
        Ok(Report {
            retired: retired.len(),
            scanned,
            orphans: removed,
        })
    }
}
