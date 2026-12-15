use super::{Database, Failure};
use crate::{MAX_FRAME, Mode};
use rusqlite::{Connection, OpenFlags};
use std::{path::Path, time::Duration};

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
            writers: Default::default(),
        })
    }

    pub(super) fn connect(&self, mode: Mode) -> Result<Connection, Failure> {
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
}
