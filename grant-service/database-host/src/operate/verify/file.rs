use super::*;
use sha2::{Digest, Sha256};
use std::{fs::File, io};

/// What is wrong with a file, if anything.
pub(super) fn problem(path: &Path, bytes: u64, sha256: &str) -> Option<String> {
    let mut hash = Sha256::new();
    match File::open(path).and_then(|mut f| io::copy(&mut f, &mut hash)) {
        Err(e) => Some(e.to_string()),
        Ok(n) if n != bytes => Some(format!("{n} bytes instead of {bytes}")),
        Ok(_) if hex::encode(hash.finalize()) != sha256 => Some("its content has changed".into()),
        Ok(_) => None,
    }
}
