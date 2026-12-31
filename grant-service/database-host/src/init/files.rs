use super::{File, Path};
use skrynia_grant_model::{Error, Random};
use std::{fs::OpenOptions, io::Read, os::unix::fs::OpenOptionsExt};

pub(super) struct Entropy;
impl Random for Entropy {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), Error> {
        File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(bytes))
            .map_err(|_| Error::RandomFailed)
    }
}

pub(super) fn exclusive(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

pub(super) fn sync_parent(path: &Path) -> std::io::Result<()> {
    File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?
    .sync_all()
}
