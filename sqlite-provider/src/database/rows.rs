use crate::Cell;
use rusqlite::{Statement, params_from_iter, types::Value};

pub(super) fn query(
    statement: &mut Statement<'_>,
    args: &[Value],
    budget: &mut usize,
) -> Result<Vec<Vec<Cell>>, &'static str> {
    let columns = statement.column_count();
    let mut cursor = statement
        .query(params_from_iter(args.iter()))
        .map_err(|_| "statement_failed")?;
    let mut rows = Vec::new();
    while let Some(row) = cursor.next().map_err(|_| "statement_failed")? {
        let row = (0..columns)
            .map(|i| Cell::from_sql(row.get_ref(i).map_err(|_| ())?))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "invalid_result")?;
        let size = serde_json::to_vec(&row)
            .map_err(|_| "invalid_result")?
            .len()
            .saturating_add(1);
        *budget = budget.checked_sub(size).ok_or("result_too_large")?;
        rows.push(row);
    }
    Ok(rows)
}
