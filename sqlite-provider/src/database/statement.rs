use super::rows;
use crate::{Cell, Rows, Statement};
use rusqlite::{Connection, params_from_iter};

pub(super) fn execute(
    conn: &Connection,
    spec: &Statement,
    budget: &mut usize,
) -> Result<Rows, &'static str> {
    let args = spec
        .params
        .iter()
        .map(Cell::sql)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "invalid_parameter")?;
    let mut statement = conn.prepare(&spec.sql).map_err(|_| "statement_rejected")?;
    let readonly = statement.readonly();
    if readonly && spec.expect_changes.is_some() {
        return Err("invalid_precondition");
    }
    let (changes, rows) = if statement.column_count() == 0 {
        let changes = statement
            .execute(params_from_iter(args.iter()))
            .map_err(|_| "statement_failed")? as u64;
        (changes, vec![])
    } else {
        let rows = rows::query(&mut statement, &args, budget)?;
        (if readonly { 0 } else { conn.changes() }, rows)
    };
    if spec.expect_changes.is_some_and(|n| n != changes)
        || spec.expect_rows.is_some_and(|n| n != rows.len() as u64)
    {
        return Err("precondition_failed");
    }
    *budget = budget.checked_sub(32).ok_or("result_too_large")?;
    Ok(Rows { changes, rows })
}
