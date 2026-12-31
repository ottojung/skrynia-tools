use super::*;
use sha2::{Digest, Sha256};

/// Verify all bytes before acknowledging, then stream them.
pub(super) fn send(v: &ObjectVersion, f: Fd, output: i32) -> Result<(), i32> {
    let mut buf = vec![0; CHUNK];
    verify(v, &f, &mut buf)?;
    if unsafe { abi::seek(f.0, -(v.bytes as i64)) } != 0 {
        return Err(EIO);
    }
    reply(output, meta(v))?;
    let mut left = v.bytes;
    while left > 0 {
        let n = f.read(&mut buf)?;
        if n == 0 || n as u64 > left {
            return Err(EIO);
        }
        write_all(output, &buf[..n])?;
        left -= n as u64;
    }
    f.close()
}

fn verify(v: &ObjectVersion, f: &Fd, buf: &mut [u8]) -> Result<(), i32> {
    let mut hash = Sha256::new();
    let mut count = 0u64;
    loop {
        let n = f.read(buf)?;
        if n == 0 {
            break;
        }
        count = count.checked_add(n as u64).ok_or(EIO)?;
        if count > v.bytes {
            return Err(EIO);
        }
        hash.update(&buf[..n]);
    }
    if count != v.bytes || hex::encode(hash.finalize()) != v.sha256 {
        return Err(EIO);
    }
    Ok(())
}
