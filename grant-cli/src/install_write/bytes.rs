//! Small marker and active-pointer writes over the ordinary buffered API.
use super::{StepError, Writer, failed, head::sha};
use skrynia_tools::grant::{Failure, create, modify, send};

impl Writer<'_> {
    pub fn ensure_bytes(&self, key: &str, body: &[u8]) -> Result<(), StepError> {
        let digest = self.digest(body);
        if self.current(key)?.is_some() {
            return self.verify(key, &digest);
        }
        match send(
            self.t,
            self.endpoint,
            self.program,
            create(self.token, key, body),
        ) {
            Ok((result, _)) if sha(&result) == Some(&digest) => Ok(()),
            Ok(_) => Err((2, "acknowledged digest mismatch".into())),
            Err(Failure::Denied(_, name)) if name == "object_exists" => self.verify(key, &digest),
            Err(e) => Err(failed(e)),
        }
    }
    pub fn activate(&self, key: &str, body: &[u8]) -> Result<&'static str, StepError> {
        let digest = self.digest(body);
        let current = self.current(key)?;
        if current.as_deref() == Some(&digest) {
            return Ok("unchanged");
        }
        let (built, status) = match current {
            None => (create(self.token, key, body), "created"),
            Some(old) => (modify(self.token, key, Some(&old), body), "updated"),
        };
        let (result, _) = send(self.t, self.endpoint, self.program, built).map_err(failed)?;
        if sha(&result) != Some(&digest) {
            return Err((2, "acknowledged digest mismatch".into()));
        }
        Ok(status)
    }
}
