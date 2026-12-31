use super::{Cell, Error, Executor, Plan, Result};

impl Plan {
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

    /// Append a check that always fails with this error.
    pub fn reject(&mut self, error: impl Into<Error>) {
        self.require("SELECT 1 WHERE 0", vec![], error);
    }

    /// Reject, but let any earlier check of the plan fail first.
    pub fn deny<T>(mut self, executor: &impl Executor, error: impl Into<Error>) -> Result<T> {
        self.reject(error);
        self.run(executor)?;
        Err(Error::Database)
    }
}
