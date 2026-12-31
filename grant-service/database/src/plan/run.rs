use super::{Batch, Error, Executor, NoReply, Plan, Reply, Result, Rows};

impl Plan {
    pub fn run(self, executor: &impl Executor) -> Result<Vec<Rows>> {
        self.run_with(|batch, capacity| executor.execute(batch, capacity))
    }

    /// Only for monotonic updates to an existing, never-reused staging name.
    /// A lost provider acknowledgement may mean the first update committed.
    /// Replay the identical batch once, never an object commit or name allocation.
    pub fn run_staging_update(self, executor: &impl Executor) -> Result<Vec<Rows>> {
        self.run_with(|batch, capacity| {
            executor
                .execute(batch, capacity)
                .or_else(|_| executor.execute(batch, capacity))
        })
    }

    pub(super) fn run_with(
        self,
        execute: impl FnOnce(&Batch, usize) -> std::result::Result<Reply, NoReply>,
    ) -> Result<Vec<Rows>> {
        match execute(&self.batch, self.capacity).map_err(|_| Error::Database)? {
            Reply::Committed { results } if results.len() == self.denials.len() => Ok(results),
            Reply::Rejected { step: _, code } if code == "busy" => Err(Error::Busy),
            Reply::Rejected { step, code } if code == "precondition_failed" => Err(self
                .denials
                .into_iter()
                .nth(step)
                .flatten()
                .unwrap_or(Error::Database)),
            Reply::Rejected { step, code }
                if step == self.denials.len() && code.starts_with("publication_") =>
            {
                Err(Error::Push("publication_rejected"))
            }
            _ => Err(Error::Database),
        }
    }
}
