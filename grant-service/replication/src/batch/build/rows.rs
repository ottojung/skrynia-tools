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

/// The rows the other host must undo, unless they were sent already.
pub(super) fn requested(tx: &Connection, req: &Request, out: &mut Out<impl Write>) -> Result<()> {
    let mut logged =
        tx.prepare("SELECT 1 FROM change_log WHERE tbl=?1 AND key=?2 AND sequence>?3")?;
    for (name, key) in &req.keys {
        if !logged.exists((name, key, req.base))? {
            let value = read(tx, table(name)?, key)?;
            out.row(name, key.clone(), None, value)?;
        }
    }
    Ok(())
}
