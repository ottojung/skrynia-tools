//! Explicit opt-in retry of exact BUSY(11) rejections for `CasCell`.
use super::{CasCell, PutOutcome};
#[cfg(test)]
use super::{SkryniaClient, wire::native};
use anyhow::Result;
#[cfg(test)]
mod e2e_helpers;
mod run;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_e2e;
#[cfg(test)]
mod tests_e2e_unknown;
#[cfg(test)]
mod tests_errors;

impl<'a> CasCell<'a> {
    /// Opt-in BUSY retry. `next` may be replayed after a structured conflict
    /// (pure/idempotent in effect); `on_busy` is called only after a BUSY
    /// response when another attempt remains (zero-based BUSY attempt index).
    pub fn update_with_busy_retry(
        &self,
        attempts: usize,
        mut on_busy: impl FnMut(usize) -> Result<()>,
        mut next: impl FnMut(&[u8]) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        let mut applied = Vec::new();
        run::run_attempts(attempts, &mut on_busy, || {
            let (old, digest) = self
                .read()?
                .ok_or_else(|| anyhow::anyhow!("object is missing"))?;
            let proposed = next(&old)?;
            let out = self
                .client
                .compare_replace_outcome(&self.key, &proposed, &digest)?;
            applied = proposed;
            Ok(out)
        })?;
        Ok(applied)
    }
}
