//! Stream a response object to disk and verify the acknowledged digest.
use super::Failure;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};

const CHUNK: usize = 64 * 1024;

pub fn save(r: &mut impl Read, path: &str, result: &Value) -> Result<(), Failure> {
    let unknown = |what: &str| Failure::Unknown(what.to_string());
    let sha = result
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| unknown("missing digest"))?;
    let len = result
        .get("bytes")
        .and_then(Value::as_u64)
        .ok_or_else(|| unknown("missing length"))?;
    let tmp = format!("{path}.part");
    let mut file = File::create(&tmp).map_err(|e| unknown(&e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; CHUNK];
    let mut total = 0u64;
    let outcome = (|| -> std::io::Result<()> {
        loop {
            let n = r.read(&mut buf)?;
            if n == 0 {
                return Ok(());
            }
            total += n as u64;
            hasher.update(&buf[..n]);
            file.write_all(&buf[..n])?;
        }
    })()
    .and_then(|()| file.sync_all());
    if let Err(e) = outcome {
        let _ = std::fs::remove_file(&tmp);
        return Err(unknown(&e.to_string()));
    }
    if total != len || hex::encode(hasher.finalize()) != sha {
        let _ = std::fs::remove_file(&tmp);
        return Err(unknown("read digest mismatch"));
    }
    std::fs::rename(&tmp, path).map_err(|e| unknown(&e.to_string()))
}
