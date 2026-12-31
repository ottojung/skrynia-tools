use super::*;

impl Upload<'_> {
    pub(super) fn receive(
        &self,
        input: &mut InputReader,
        version: &str,
    ) -> Result<Result<ObjectVersion, StageError>, i32> {
        let p = path(version);
        let raw = unsafe { abi::open_disk(p.as_ptr() as u64, p.len() as u64, 14) };
        if raw < 0 {
            // Exclusive-open failure is unexpected. Do not remove an existing
            // file ourselves; the reservation becomes reclamation work.
            let _ = self.db.abandon_version(version);
            return Err(EIO);
        }
        let staged = self.fill(input, version, Fd(raw));
        if staged.is_err() {
            // No object transaction has been attempted; failure to discard
            // leaves the expired staging reservation for the collector.
            let _ = self.discard(version);
        }
        Ok(staged)
    }

    fn fill(
        &self,
        input: &mut InputReader,
        version: &str,
        file: Fd,
    ) -> Result<ObjectVersion, StageError> {
        let mut stage = Stage::new(self.db, version, file)?;
        let mut buf = vec![0; CHUNK];
        loop {
            let n = input.read(&mut buf).map_err(|_| EIO)?;
            if n == 0 {
                break;
            }
            stage.write(&buf[..n])?;
        }
        let v = stage.finish()?;
        self.disk.sync_parent(&path(version))?;
        Ok(v)
    }
}
