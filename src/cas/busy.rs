//! Explicit opt-in retry of exact BUSY(11) rejections for `CasCell`.
//!
//! The default `CasCell::update` is unchanged. This facility retries only a
//! definitive BUSY (mutation lock unavailable, no state change) or rereads and
//! recomputes after a structured conflict. Errors, malformed frames and any
//! uncertain transport outcome are propagated and never replayed.
use super::CasCell;
use super::wire::native::PutOutcome;
use anyhow::{Result, bail};

/// Finite budget for one logical update; `attempts` includes the first try.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BusyRetry {
    pub attempts: usize,
}

/// Retry only definitive, no-state-change outcomes. Kept as a pure decision
/// loop so deterministic scripted outcomes can drive it in tests.
pub(crate) fn run_attempts<A>(attempts: usize, mut attempt: A) -> Result<()>
where
    A: FnMut() -> Result<PutOutcome>,
{
    if attempts == 0 {
        bail!("busy retry budget requires at least one attempt");
    }
    for _ in 0..attempts {
        match attempt()? {
            PutOutcome::Applied => return Ok(()),
            PutOutcome::Conflict | PutOutcome::Busy => continue,
            PutOutcome::Unknown => bail!("write outcome unknown; refusing to replay"),
        }
    }
    bail!("busy retry budget exhausted")
}

impl<'a> CasCell<'a> {
    /// Opt-in: retry BUSY within a finite budget; reread/recompute on conflict.
    /// Any error or unknown outcome stops immediately without replaying.
    pub fn update_with_busy_retry(
        &self,
        retry: BusyRetry,
        mut next: impl FnMut(&[u8]) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        let mut applied = Vec::new();
        run_attempts(retry.attempts, || {
            let (old, digest) = self
                .read()?
                .ok_or_else(|| anyhow::anyhow!("object is missing"))?;
            let proposed = next(&old)?;
            let outcome = self
                .client
                .compare_replace_outcome(&self.key, &proposed, &digest)?;
            applied = proposed;
            Ok(outcome)
        })?;
        Ok(applied)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_errors;
