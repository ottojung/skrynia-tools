//! SHA-256 over a file in bounded memory, never loading it whole.
use std::io::Read;

pub fn hash_file(path: &std::path::Path) -> Result<(u64, String), String> {
    use sha2::Digest;
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = [0u8; 65536];
    let mut size = 0u64;
    loop {
        match file.read(&mut buf) {
            Ok(0) => return Ok((size, hex::encode(hasher.finalize()))),
            Ok(n) => {
                size = size.checked_add(n as u64).ok_or("file length overflow")?;
                hasher.update(&buf[..n]);
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}
