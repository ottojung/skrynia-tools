//! Trusted local version collector. All names come from the database or a
//! bounded directory scan verified against it. Never follow symlinks.
use crate::{Error, Executor, Metadata};
use std::{
    fs::{self, File, ReadDir},
    io,
    path::{Path, PathBuf},
};

mod file;
mod report;
mod scan;
mod tick;

pub use report::{Failure, Report};

pub struct Reclaimer<E> {
    metadata: Metadata<E>,
    dir: PathBuf,
    scan: Option<ReadDir>,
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
}
