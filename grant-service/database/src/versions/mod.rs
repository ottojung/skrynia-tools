//! Private version lifecycle. The database allocates non-reused names,
//! fences abandoned uploads and records reclamation work. No filesystem
//! effect is performed inside a SQLite transaction.
use super::*;

mod budget;
mod expire;
mod orphans;
mod reserve;
mod retired;
mod upload;

pub use budget::StagingBudget;

pub const UPLOAD_LEASE_MS: u64 = 300_000;
pub const UPLOAD_RENEW_MS: u64 = 30_000;
pub const DEFAULT_STAGE_BYTES: u64 = 20_000_000_000;
pub const DEFAULT_STAGE_UPLOADS: u64 = 1024;
pub const MAX_OBJECT_BYTES: u64 = 10_000_000_000;
fn lease(now: u64) -> Result<Cell> {
    Ok(Cell::Integer(
        i64::try_from(now.checked_add(UPLOAD_LEASE_MS).ok_or(Error::Database)?)
            .map_err(|_| Error::Database)?,
    ))
}

fn limit(n: usize) -> Result<Cell> {
    if !(1..=1000).contains(&n) {
        return Err(Error::Database);
    }
    Ok(Cell::Integer(n as i64))
}

fn version_row(row: &[Cell]) -> Result<String> {
    let [v] = row else {
        return Err(Error::Database);
    };
    let v = text(v)?;
    if !identifier(&v) {
        return Err(Error::Database);
    }
    Ok(v)
}

/// Consume the reservation inside the final object transaction. Rollback
/// preserves it; a collector that wins first prevents the write.
pub(crate) fn consume(p: &mut Plan, version: &str, bytes: u64) {
    p.change(
        "DELETE FROM staged_versions WHERE version=?1 AND reserved_bytes>=?2",
        vec![cell(version), Cell::Integer(bytes as i64)],
        Error::Busy,
    );
}
