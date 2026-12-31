use super::*;

/// The step returned holds the number of the key's newest attempt.
pub(super) fn add_attempt(p: &mut Plan, key: &str) -> usize {
    p.add(
        "SELECT attempt FROM publication_pending WHERE key=?1",
        vec![cell(key)],
    )
}

/// None when the key is settled.
pub(super) fn attempt(rows: &[Vec<Cell>]) -> Result<Option<i64>> {
    match rows.first().map(Vec::as_slice) {
        None => Ok(None),
        Some([Cell::Integer(n)]) => Ok(Some(*n)),
        Some(_) => Err(Error::Database),
    }
}
