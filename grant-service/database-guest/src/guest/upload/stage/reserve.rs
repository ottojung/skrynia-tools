use super::*;

const RESERVE_STEP: u64 = 4 * 1024 * 1024;

impl Stage<'_> {
    pub(in super::super) fn write(&mut self, chunk: &[u8]) -> Result<(), StageError> {
        let time = clock()?;
        if time >= self.next_renew {
            self.renew(time)?;
        }
        self.bytes = self.bytes.checked_add(chunk.len() as u64).ok_or(EIO)?;
        if self.bytes > MAX_OBJECT_BYTES {
            return Err(StageError::TooLarge);
        }
        if self.bytes > self.reserved {
            self.reserve(time)?;
        }
        self.hash.update(chunk);
        Ok(write_all(self.file.0, chunk)?)
    }

    pub(super) fn renew(&mut self, time: u64) -> Result<(), StageError> {
        self.db.renew_version(self.version, time)?;
        self.next_renew = time.saturating_add(UPLOAD_RENEW_MS);
        Ok(())
    }

    fn reserve(&mut self, time: u64) -> Result<(), StageError> {
        let target = self
            .bytes
            .div_ceil(RESERVE_STEP)
            .saturating_mul(RESERVE_STEP)
            .min(MAX_OBJECT_BYTES);
        let reserve = |bytes| self.db.reserve_upload_bytes(self.version, time, bytes);
        // Avoid failing a small final write just because its next
        // reservation block would exceed the remaining budget.
        self.reserved = match reserve(target) {
            Err(Error::Busy) if target > self.bytes => {
                reserve(self.bytes)?;
                self.bytes
            }
            result => result.map(|()| target)?,
        };
        self.next_renew = time.saturating_add(UPLOAD_RENEW_MS);
        Ok(())
    }
}
