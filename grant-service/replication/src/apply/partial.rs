use super::*;

/// Remove partial downloads left by a crash. The stage directory is small and
/// on the same filesystem as the versions.
pub fn clean_partial(stage: &Path) -> Result<()> {
    for entry in fs::read_dir(stage)? {
        let entry = entry?;
        if entry
            .file_name()
            .as_encoded_bytes()
            .starts_with(b".incoming-")
        {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Copy into file while checking length and digest.
pub fn verified(mut from: impl std::io::Read, w: &Wanted, to: &mut impl Write) -> Result<()> {
    use sha2::{Digest, Sha256};
    let (mut hash, mut count, mut buf) = (Sha256::new(), 0u64, vec![0; 64 * 1024]);
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > w.bytes {
            return Err("object file is too long".into());
        }
        hash.update(&buf[..n]);
        to.write_all(&buf[..n])?;
    }
    if count != w.bytes || hex::encode(hash.finalize()) != w.sha256 {
        return Err("object file does not match its digest".into());
    }
    Ok(())
}
