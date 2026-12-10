//! Stream create-only asset files; a lost acknowledgement is never retried.
use super::{StepError, Writer, failed, head::sha};
use skrynia_tools::grant::{BodySource, Failure, create};
use std::path::Path;

impl Writer<'_> {
    pub fn ensure_file(&self, key: &str, path: &Path, digest: &str) -> Result<(), StepError> {
        if self.current(key)?.is_some() {
            return self.verify(key, digest);
        }
        let (header, _) = create(self.token, key, &[]).map_err(|e| (3, e.to_string()))?;
        match self.t.send_stream(
            self.endpoint,
            self.program,
            &header,
            BodySource::File(path.to_path_buf()),
            None,
        ) {
            Ok(result) if sha(&result) == Some(digest) => Ok(()),
            Ok(_) => Err((2, "acknowledged digest mismatch".into())),
            Err(Failure::Denied(_, name)) if name == "object_exists" => self.verify(key, digest),
            Err(e) => Err(failed(e)),
        }
    }
}
