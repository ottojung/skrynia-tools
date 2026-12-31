use super::*;
use rusqlite::config::DbConfig;

mod absent;
mod log;
mod rows;
mod state;
mod versions;
struct Install<'a> {
    tx: &'a Connection,
    before: store::Host,
    rows: i64,
    changed: i64,
    released: Vec<String>,
}

pub fn install(conn: &mut Connection, file: &mut File, req: &Request) -> Result<Header> {
    // The batch already holds what the service's triggers and cascades did.
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)?;
    conn.pragma_update(None, "foreign_keys", false)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let h = store::host(&tx)?;
    if h.role != Role::Replica || h.term != req.term {
        return Err("this host's role changed during the copy".into());
    }
    let header = scan(file, |_, _, _, _| Ok(()))?;
    if header.term < h.term || (!header.full && header.base != req.base) {
        return Err("the batch does not match the request".into());
    }
    let mut into = Install {
        tx: &tx,
        rows: h.rows,
        changed: h.changed,
        released: vec![],
        before: h,
    };
    into.undo(file, &header)?;
    into.copy(file)?;
    into.retire()?;
    into.finish(&header)?;
    drop(into);
    tx.commit()?;
    Ok(header)
}

/// Read the batch from its beginning.
fn scan(
    file: &mut File,
    each: impl FnMut(&str, &str, Option<i64>, Option<&[Value]>) -> Result<()>,
) -> Result<Header> {
    file.seek(SeekFrom::Start(0))?;
    batch::scan(&*file, each)
}
