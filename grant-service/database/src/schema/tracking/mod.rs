//! Which rows are replicated, and the triggers that log their changes.
//! Every change takes the next sequence number. A row has one log record, so
//! changing it again only moves that record. Everything newer than a position
//! is therefore found through one index, in work proportional to the changes.
mod tables;
mod triggers;

pub use tables::TABLES;
pub(crate) use triggers::triggers;

pub struct Table {
    pub name: &'static str,
    pub key: &'static [&'static str],
    pub columns: &'static [&'static str],
}

/// The first `width` columns are the key.
const fn table(name: &'static str, width: usize, columns: &'static [&'static str]) -> Table {
    let key = columns.split_at(width).0;
    Table { name, key, columns }
}
