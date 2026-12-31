use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StagingBudget {
    pub max_bytes: u64,
    pub max_uploads: u64,
    pub bytes: u64,
    pub uploads: u64,
}

impl<E: Executor> Metadata<E> {
    /// Operator configuration, not a public grant operation. Lowering a limit
    /// below current usage fails rather than silently evicting active uploads.
    pub fn configure_staging(&self, max_bytes: u64, max_uploads: u64) -> Result<()> {
        if !finite(max_bytes) || !(1..=1_000_000).contains(&max_uploads) {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Write);
        p.change(
            "UPDATE staging_budget SET max_bytes=?1,max_uploads=?2 WHERE singleton=1 AND bytes<=?1 AND uploads<=?2",
            vec![Cell::Integer(max_bytes as i64),Cell::Integer(max_uploads as i64)],
            Error::Busy,
        );
        p.run(&self.executor)?;
        Ok(())
    }

    pub fn staging_budget(&self) -> Result<StagingBudget> {
        let mut p = Plan::new(Mode::Read);
        p.add(
            "SELECT max_bytes,max_uploads,bytes,uploads FROM staging_budget WHERE singleton=1",
            vec![],
        );
        let r = p.run(&self.executor)?;
        let row = one(&r[0])?;
        let [max_bytes, max_uploads, bytes, uploads] = row else {
            return Err(Error::Database);
        };
        Ok(StagingBudget {
            max_bytes: number(max_bytes)?,
            max_uploads: number(max_uploads)?,
            bytes: number(bytes)?,
            uploads: number(uploads)?,
        })
    }
}
