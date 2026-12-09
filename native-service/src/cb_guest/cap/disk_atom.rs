use super::disk_read::close;
use super::disk_rm::{rename_sync, sync_dir};
use super::disk_write::{mkdir_p, write_bytes};
use super::{call, wire};
pub fn write_atomic(path: &str, bytes: &[u8]) -> Result<(), i32> {
    let (dir, _) = path.rsplit_once('/').ok_or(-1)?;
    write_atomic_in(path, dir, bytes)
}
pub fn write_atomic_in(path: &str, staging: &str, bytes: &[u8]) -> Result<(), i32> {
    let (dir, _) = path.rsplit_once('/').ok_or(-1)?;
    mkdir_p(dir)?;
    if staging != dir {
        mkdir_p(staging)?;
    }
    let mut rr = vec![wire::RANDOM];
    wire::put_u32(&mut rr, 128);
    let (n, rnd) = call::call(&rr)?;
    // RANDOM replies with the exact byte count: 128 bits must be 16 bytes. A
    // short or malformed reply would yield a predictable temporary name.
    if n != 16 || rnd.len() != 16 {
        return Err(if n < 0 { n } else { -1 });
    }
    let tmp = format!("{staging}/.{}.tmp", wire::hex(&rnd));
    let mut o = vec![wire::OPEN_DISK];
    wire::put_bytes(&mut o, tmp.as_bytes());
    wire::put_u32(&mut o, 15);
    let fd = wire::descriptor_reply(call::call(&o))?;
    if fd < 0 {
        return Err(fd);
    }
    let mut res = write_bytes(fd, bytes);
    if res.is_ok() {
        // write_bytes already synced the file; this second sync is retained
        // so a genuine sync failure during the atomic commit still surfaces.
        let mut s = vec![wire::SYNC];
        wire::put_u32(&mut s, fd as u32);
        res = call::status_code(&s);
    }
    // A failed close is a real durability failure, never silently ignored.
    res = res.and(close(fd));
    if let Err(e) = res {
        let mut d = vec![wire::DELETE];
        wire::put_bytes(&mut d, tmp.as_bytes());
        let _ = call::status(&d);
        return Err(e);
    }
    rename_sync(&tmp, path, dir)?;
    if staging != dir {
        sync_dir(staging)?;
    }
    Ok(())
}
