use skrynia_sqlite_provider::{Batch, Cell, Mode, Reply, Rows, Statement};

mod cell;
mod error;
mod executor;
mod expect;
#[cfg(target_arch = "wasm32")]
mod publication;
mod run;

pub(crate) use cell::{cell, number, one, optional_number, optional_text, text};
pub use error::{Error, Result};
pub use executor::*;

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
}
