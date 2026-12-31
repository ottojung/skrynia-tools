use crate::Executor;
use skrynia_grant_model::Error as Denial;
use skrynia_sqlite_provider::{Batch, Cell, Mode, Reply, Rows, Statement};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Denied(Denial),
    Busy,
    OutboxFull,
    Push(&'static str),
    Database,
}
impl From<Denial> for Error {
    fn from(e: Denial) -> Self {
        Self::Denied(e)
    }
}
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) struct Plan {
    batch: Batch,
    denials: Vec<Option<Error>>,
    capacity: usize,
}
impl Plan {
    pub fn new(mode: Mode) -> Self {
        Self {
            batch: Batch {
                mode,
                statements: vec![],
            },
            denials: vec![],
            capacity: 64 * 1024,
        }
    }
    pub fn output_capacity(&mut self, size: usize) {
        self.capacity = size;
    }
    pub fn add(&mut self, sql: &str, params: Vec<Cell>) -> usize {
        let i = self.batch.statements.len();
        self.batch.statements.push(Statement {
            sql: sql.into(),
            params,
            expect_changes: None,
            expect_rows: None,
        });
        self.denials.push(None);
        i
    }
    pub fn require(&mut self, sql: &str, params: Vec<Cell>, error: impl Into<Error>) {
        let i = self.add(sql, params);
        self.batch.statements[i].expect_rows = Some(1);
        self.denials[i] = Some(error.into());
    }
    pub fn change(&mut self, sql: &str, params: Vec<Cell>, error: impl Into<Error>) {
        let i = self.add(sql, params);
        self.batch.statements[i].expect_changes = Some(1);
        self.denials[i] = Some(error.into());
    }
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
    #[cfg(target_arch = "wasm32")]
    pub fn run_publication(
        self,
        destination: &str,
        action: skrynia_sqlite_provider::PublicationAction,
    ) -> Result<Vec<Rows>> {
        self.run_with(|batch, capacity| {
            skrynia_sqlite_provider::publish(
                &skrynia_sqlite_provider::PublicationBatch {
                    batch,
                    destination,
                    action,
                },
                capacity,
            )
            .map_err(|_| ())
        })
    }
    fn run_with(
        self,
        execute: impl FnOnce(&Batch, usize) -> std::result::Result<Reply, ()>,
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
pub(crate) fn cell(s: impl Into<String>) -> Cell {
    Cell::Text(s.into())
}
pub(crate) fn number(c: &Cell) -> Result<u64> {
    if let Cell::Integer(n) = c {
        u64::try_from(*n).map_err(|_| Error::Database)
    } else {
        Err(Error::Database)
    }
}
pub(crate) fn text(c: &Cell) -> Result<String> {
    if let Cell::Text(s) = c {
        Ok(s.clone())
    } else {
        Err(Error::Database)
    }
}
pub(crate) fn optional_text(c: &Cell) -> Result<Option<String>> {
    if matches!(c, Cell::Null) {
        Ok(None)
    } else {
        text(c).map(Some)
    }
}
pub(crate) fn optional_number(c: &Cell) -> Result<Option<u64>> {
    if matches!(c, Cell::Null) {
        Ok(None)
    } else {
        number(c).map(Some)
    }
}
