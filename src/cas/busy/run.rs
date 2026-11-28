use super::PutOutcome;
use anyhow::{Result, bail};

pub(crate) fn run_attempts<A, B>(attempts: usize, mut on_busy: B, mut attempt: A) -> Result<()>
where
    A: FnMut() -> Result<PutOutcome>,
    B: FnMut(usize) -> Result<()>,
{
    if attempts == 0 {
        bail!("busy retry budget requires at least one attempt");
    }
    for i in 0..attempts {
        match attempt()? {
            PutOutcome::Applied => return Ok(()),
            PutOutcome::Conflict => continue,
            PutOutcome::Busy => {
                if i + 1 >= attempts {
                    bail!("busy retry budget exhausted");
                }
                on_busy(i)?;
                continue;
            }
            PutOutcome::Unknown => bail!("write outcome unknown; refusing to replay"),
        }
    }
    bail!("busy retry budget exhausted")
}
