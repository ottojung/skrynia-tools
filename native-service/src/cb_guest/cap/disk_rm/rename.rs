use super::{call, sync_dir, wire};

fn rename(tmp: &str, path: &str) -> Result<(), wire::StatusError> {
    let mut rn = vec![wire::RENAME];
    wire::put_bytes(&mut rn, tmp.as_bytes());
    wire::put_bytes(&mut rn, path.as_bytes());
    call::status(&rn)
}
/// An uncommitted scratch file can be discarded after a definitive rejection.
pub fn rename_sync(tmp: &str, path: &str, dir: &str) -> Result<(), i32> {
    match rename(tmp, path) {
        Err(wire::StatusError::Rejected(n)) => {
            let mut d = vec![wire::DELETE];
            wire::put_bytes(&mut d, tmp.as_bytes());
            let _ = call::status(&d);
            Err(n)
        }
        Ok(()) => sync_dir(dir),
        Err(e) => Err(e.code()),
    }
}
/// A journal-owned source must survive every failed publication.
pub fn publish_staged(staged: &str, path: &str, dir: &str) -> Result<(), i32> {
    let (source, _) = staged.rsplit_once('/').ok_or(-3)?;
    rename(staged, path).map_err(wire::StatusError::code)?;
    sync_dir(dir)?;
    if source != dir {
        sync_dir(source)?;
    }
    Ok(())
}
