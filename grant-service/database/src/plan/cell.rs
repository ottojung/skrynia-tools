use super::{Error, Result};
use skrynia_sqlite_provider::{Cell, Rows};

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

/// The only row of a statement that must return exactly one.
pub(crate) fn one(rows: &Rows) -> Result<&[Cell]> {
    match rows.rows.as_slice() {
        [row] => Ok(row),
        _ => Err(Error::Database),
    }
}
