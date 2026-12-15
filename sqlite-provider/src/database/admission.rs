use super::Failure;
use crate::Mode;
use rusqlite::{Connection, Transaction, TransactionBehavior};

pub(super) fn begin(conn: &mut Connection, mode: Mode) -> Result<Option<Transaction<'_>>, Failure> {
    let behavior = match mode {
        Mode::Read => TransactionBehavior::Deferred,
        Mode::Write => TransactionBehavior::Immediate,
    };
    match conn.transaction_with_behavior(behavior) {
        Ok(tx) => Ok(Some(tx)),
        Err(rusqlite::Error::SqliteFailure(e, _))
            if matches!(
                e.code,
                rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}
