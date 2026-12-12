//! Expose an exact immutable snapshot without sending its contents again.
use super::{StepError, Writer, failed};
use skrynia_tools::grant::{publish, send};

impl Writer<'_> {
    pub fn publish(&self, key: &str, digest: &str) -> Result<(), StepError> {
        send(
            self.t,
            self.endpoint,
            self.program,
            publish(self.token, key, digest),
        )
        .map(|_| ())
        .map_err(failed)
    }
}
