//! Generic SQLite transactions. Grant policy stays in the WASM program.
//! Each batch owns a connection and a transaction. No host transaction handle
//! survives a call, so a guest trap cannot strand a database lock.
use crate::{Batch, Cell, MAX_FRAME, Mode, Reply, Rows, Statement};
use rusqlite::{
    Connection, OpenFlags, TransactionBehavior,
    hooks::{AuthAction, AuthContext, Authorization},
    params_from_iter,
    types::{Value, ValueRef},
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

impl Cell {
    fn sql(&self) -> Result<Value, ()> {
        Ok(match self {
            Self::Null => Value::Null,
            Self::Integer(n) => Value::Integer(*n),
            Self::Real(n) if n.is_finite() => Value::Real(*n),
            Self::Real(_) => return Err(()),
            Self::Text(s) => Value::Text(s.clone()),
            Self::Blob(s) => Value::Blob(hex::decode(s).map_err(|_| ())?),
        })
    }
    fn from_sql(value: ValueRef<'_>) -> Result<Self, ()> {
        Ok(match value {
            ValueRef::Null => Self::Null,
            ValueRef::Integer(n) => Self::Integer(n),
            ValueRef::Real(n) if n.is_finite() => Self::Real(n),
            ValueRef::Real(_) => return Err(()),
            ValueRef::Text(s) => Self::Text(std::str::from_utf8(s).map_err(|_| ())?.into()),
            ValueRef::Blob(s) => Self::Blob(hex::encode(s)),
        })
    }
}

/// Host errors, especially commit failures, are not definitive rejections.
/// A transport must trap/return unknown outcome instead of replaying them.
#[derive(Debug)]
pub enum Failure {
    Sql(rusqlite::Error),
    Frame,
}
impl From<rusqlite::Error> for Failure {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sql(value)
    }
}

#[derive(Clone)]
pub struct Database {
    path: PathBuf,
}
impl Database {
    /// The path is selected by the operator, not by a guest request.
    pub fn initialize(path: &Path) -> Result<Self, Failure> {
        let connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        let journal: String = connection.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        if journal != "wal" {
            return Err(Failure::Frame);
        }
        Ok(Self {
            path: path.to_owned(),
        })
    }

    fn connect(&self, mode: Mode) -> Result<Connection, Failure> {
        let flags = match mode {
            Mode::Read => OpenFlags::SQLITE_OPEN_READ_ONLY,
            Mode::Write => OpenFlags::SQLITE_OPEN_READ_WRITE,
        } | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(&self.path, flags)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.set_limit(
            rusqlite::limits::Limit::SQLITE_LIMIT_LENGTH,
            MAX_FRAME as i32,
        )?;
        conn.set_limit(
            rusqlite::limits::Limit::SQLITE_LIMIT_SQL_LENGTH,
            MAX_FRAME as i32,
        )?;
        conn.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL;",
        )?;
        Ok(conn)
    }

    /// Input and output bounds are enforced before commit. A result that
    /// cannot fit the caller's output buffer rolls back rather than committing
    /// an operation whose acknowledgement cannot be returned.
    pub fn transact(&self, raw: &[u8], output_capacity: usize) -> Result<Vec<u8>, Failure> {
        if raw.len() > MAX_FRAME || output_capacity < 128 || output_capacity > MAX_FRAME {
            return Err(Failure::Frame);
        }
        let batch: Batch = serde_json::from_slice(raw).map_err(|_| Failure::Frame)?;
        let mut conn = self.connect(batch.mode)?;
        let writable = matches!(batch.mode, Mode::Write);
        let tx = match conn.transaction_with_behavior(if writable {
            TransactionBehavior::Immediate
        } else {
            TransactionBehavior::Deferred
        }) {
            Ok(tx) => tx,
            Err(rusqlite::Error::SqliteFailure(e, _))
                if matches!(
                    e.code,
                    rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                ) =>
            {
                return encode(
                    &Reply::Rejected {
                        step: 0,
                        code: "busy".into(),
                    },
                    output_capacity,
                );
            }
            Err(e) => return Err(e.into()),
        };
        // The batch alone owns transaction control. No ATTACH, PRAGMA,
        // extension loading, virtual tables, or other external database.
        tx.authorizer(Some(move |ctx: AuthContext<'_>| authorize(ctx, writable)));
        let mut result = Vec::new();
        let mut budget = output_capacity.saturating_sub(128);
        let mut rejected = None;
        for (i, stmt) in batch.statements.iter().enumerate() {
            match execute(&tx, stmt, &mut budget) {
                Ok(rows) => result.push(rows),
                Err(code) => {
                    rejected = Some((i, code));
                    break;
                }
            }
        }
        tx.authorizer(None::<fn(AuthContext<'_>) -> Authorization>);
        if let Some((step, code)) = rejected {
            tx.rollback()?;
            return encode(
                &Reply::Rejected {
                    step,
                    code: code.into(),
                },
                output_capacity,
            );
        }
        let response = match encode(&Reply::Committed { results: result }, output_capacity) {
            Ok(bytes) => bytes,
            Err(_) => {
                tx.rollback()?;
                return encode(
                    &Reply::Rejected {
                        step: batch.statements.len(),
                        code: "result_too_large".into(),
                    },
                    output_capacity,
                );
            }
        };
        tx.commit()?;
        Ok(response)
    }
}

fn encode(reply: &Reply, cap: usize) -> Result<Vec<u8>, Failure> {
    let bytes = serde_json::to_vec(reply).map_err(|_| Failure::Frame)?;
    if bytes.len() > cap {
        return Err(Failure::Frame);
    }
    Ok(bytes)
}

fn authorize(ctx: AuthContext<'_>, write: bool) -> Authorization {
    use AuthAction::*;
    use Authorization::*;
    if ctx.database_name.is_some_and(|n| n != "main") {
        return Deny;
    }
    match ctx.action {
        Read { .. } | Select | Recursive => Allow,
        Function { function_name } if !function_name.eq_ignore_ascii_case("load_extension") => {
            Allow
        }
        Insert { .. }
        | Update { .. }
        | Delete { .. }
        | CreateTable { .. }
        | CreateIndex { .. }
        | CreateTrigger { .. }
        | CreateView { .. }
        | DropTable { .. }
        | DropIndex { .. }
        | DropTrigger { .. }
        | DropView { .. }
        | AlterTable { .. }
        | Reindex { .. }
        | Analyze { .. }
            if write =>
        {
            Allow
        }
        _ => Deny,
    }
}

fn execute(conn: &Connection, spec: &Statement, budget: &mut usize) -> Result<Rows, &'static str> {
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
    let mut rows = Vec::new();
    let changes;
    if statement.column_count() == 0 {
        changes = statement
            .execute(params_from_iter(args.iter()))
            .map_err(|_| "statement_failed")? as u64;
    } else {
        let columns = statement.column_count();
        let mut cursor = statement
            .query(params_from_iter(args.iter()))
            .map_err(|_| "statement_failed")?;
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
        drop(cursor);
        changes = if readonly { 0 } else { conn.changes() };
    }
    if spec.expect_changes.is_some_and(|n| n != changes)
        || spec.expect_rows.is_some_and(|n| n != rows.len() as u64)
    {
        return Err("precondition_failed");
    }
    *budget = budget.checked_sub(32).ok_or("result_too_large")?;
    Ok(Rows { changes, rows })
}
