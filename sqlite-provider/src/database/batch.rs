use super::{Failure, auth, response, statement};
use crate::{Batch, Rows};
use rusqlite::{
    Transaction,
    hooks::{AuthContext, Authorization},
};

pub(super) fn execute(
    tx: Transaction<'_>,
    batch: &Batch,
    writable: bool,
    capacity: usize,
) -> Result<Vec<u8>, Failure> {
    // The batch alone owns transaction control.
    tx.authorizer(Some(move |ctx: AuthContext<'_>| {
        auth::authorize(ctx, writable)
    }));
    let mut budget = capacity.saturating_sub(128);
    let result = collect(&tx, batch, &mut budget);
    tx.authorizer(None::<fn(AuthContext<'_>) -> Authorization>);
    match result {
        Ok(rows) => response::commit(tx, rows, batch.statements.len(), capacity),
        Err((step, code)) => {
            tx.rollback()?;
            response::rejected(step, code, capacity)
        }
    }
}

fn collect(
    tx: &Transaction<'_>,
    batch: &Batch,
    budget: &mut usize,
) -> Result<Vec<Rows>, (usize, &'static str)> {
    batch
        .statements
        .iter()
        .enumerate()
        .map(|(i, stmt)| statement::execute(tx, stmt, budget).map_err(|code| (i, code)))
        .collect()
}
