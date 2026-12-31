use super::*;

pub(super) fn every(tx: &Connection, out: &mut Out<impl Write>) -> Result<()> {
    for t in TABLES {
        let mut s = tx.prepare(&format!(
            "SELECT {},json_array({}) FROM {}",
            t.columns.join(","),
            t.key.join(","),
            t.name
        ))?;
        let mut rows = s.query([])?;
        while let Some(row) = rows.next()? {
            let n = t.columns.len();
            out.row(t.name, row.get(n)?, None, Some(cells(row, n)?))?;
        }
    }
    Ok(())
}

/// Every row changed after this position, in the order of the changes.
pub(super) fn changed(tx: &Connection, base: i64, out: &mut Out<impl Write>) -> Result<()> {
    let mut s =
        tx.prepare("SELECT tbl,key,sequence FROM change_log WHERE sequence>?1 ORDER BY sequence")?;
    let mut rows = s.query([base])?;
    while let Some(row) = rows.next()? {
        let (name, key): (String, String) = (row.get(0)?, row.get(1)?);
        let value = read(tx, table(&name)?, &key)?;
        out.row(&name, key, Some(row.get(2)?), value)?;
    }
    Ok(())
}

/// The rows the other host must undo, unless they were sent already. It
/// drops its log records of them, so it needs the ones from before base again.
pub(super) fn requested(tx: &Connection, req: &Request, out: &mut Out<impl Write>) -> Result<()> {
    let mut logged = tx.prepare("SELECT sequence FROM change_log WHERE tbl=?1 AND key=?2")?;
    for (name, key) in &req.keys {
        let sequence: Option<i64> = logged.query_row((name, key), |r| r.get(0)).optional()?;
        if sequence.is_none_or(|s| s <= req.base) {
            let value = read(tx, table(name)?, key)?;
            out.row(name, key.clone(), sequence, value)?;
        }
    }
    Ok(())
}
