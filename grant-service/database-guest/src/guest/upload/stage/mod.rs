use super::*;
use sha2::{Digest, Sha256};
use skrynia_grant_database::{MAX_OBJECT_BYTES, UPLOAD_RENEW_MS};

mod reserve;

/// A reserved version being written. Its lease and byte reservation always
/// cover what has been written.
pub(super) struct Stage<'a> {
    db: &'a Metadata<Guest>,
    version: &'a str,
    file: Fd,
    next_renew: u64,
    hash: Sha256,
    bytes: u64,
    reserved: u64,
}

impl<'a> Stage<'a> {
    pub(super) fn new(
        db: &'a Metadata<Guest>,
        version: &'a str,
        file: Fd,
    ) -> Result<Self, StageError> {
        let mut stage = Self {
            db,
            version,
            file,
            next_renew: 0,
            hash: Sha256::new(),
            bytes: 0,
            reserved: 0,
        };
        // A paused invocation may have lost its lease before open.
        stage.renew(clock()?)?;
        Ok(stage)
    }

    pub(super) fn finish(self) -> Result<ObjectVersion, StageError> {
        if unsafe { abi::sync(self.file.0) } < 0 {
            return Err(StageError::Io(EIO));
        }
        self.file.close()?;
        Ok(ObjectVersion {
            bytes: self.bytes,
            sha256: hex::encode(self.hash.finalize()),
            version: self.version.into(),
        })
    }
}
