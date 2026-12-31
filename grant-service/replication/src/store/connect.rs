use super::*;
use std::{path::Path, time::Duration};

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_secs(10))?;
    conn.execute_batch("PRAGMA synchronous=FULL; PRAGMA trusted_schema=OFF;")?;
    Ok(conn)
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Turn an empty, freshly initialized database into a replica's.
pub fn make_replica(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "BEGIN IMMEDIATE;
        UPDATE replication_host SET role='replica',term=0,cleared=0,handover=NULL;
        DELETE FROM replication_terms;
        COMMIT;",
    )?;
    Ok(())
}

/// Consume the permission to serve. A later restart must check again.
pub fn start_serving(conn: &Connection) -> Result<()> {
    conn.execute("UPDATE replication_host SET cleared=0", [])?;
    Ok(())
}
