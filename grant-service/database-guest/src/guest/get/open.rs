use super::*;

/// An already-open inode survives unlink. If reclamation won between
/// selecting a row and opening its file, select the new row instead.
/// Missing bytes for the *same* committed version are corruption.
pub(super) fn open(
    db: &Metadata<Guest>,
    key: &str,
) -> Result<Result<(ObjectVersion, Fd), Error>, i32> {
    let mut missing = None;
    for _ in 0..16 {
        let v = match db.head(key) {
            Ok(v) => v,
            Err(e) => return Ok(Err(e)),
        };
        if missing.as_ref() == Some(&v.version) {
            return Err(EIO);
        }
        let p = path(&v.version);
        match unsafe { abi::open_disk(p.as_ptr() as u64, p.len() as u64, 1) } {
            ENOENT => missing = Some(v.version),
            raw if raw < 0 => return Err(EIO),
            raw => return Ok(Ok((v, Fd(raw)))),
        }
    }
    Ok(Err(Error::Busy))
}
