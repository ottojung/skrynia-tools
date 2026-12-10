//! Exact response header, then a body that is either empty or streamed.
use super::save::save;
use super::{Failure, GrantError, frame};
use serde_json::Value;
use std::io::Read;

pub fn receive(mut r: impl Read, out: Option<&str>) -> Result<Value, Failure> {
    let unknown = |what: &str| Failure::Unknown(what.to_string());
    let mut len4 = [0u8; 4];
    r.read_exact(&mut len4)
        .map_err(|_| unknown("response truncated"))?;
    let n = u32::from_le_bytes(len4) as usize;
    if n > frame::MAX_FRAME - 4 {
        return Err(unknown("response header too large"));
    }
    let mut whole = vec![0u8; 4 + n];
    whole[..4].copy_from_slice(&len4);
    r.read_exact(&mut whole[4..])
        .map_err(|_| unknown("response truncated"))?;
    let (header, _) =
        frame::decode_response(&whole).map_err(|e| Failure::Unknown(e.to_string()))?;
    if header.get("ok") == Some(&Value::Bool(true)) {
        let result = header["result"].clone();
        match out {
            Some(path) => save(&mut r, path, &result)?,
            None => empty(&mut r)?,
        }
        Ok(result)
    } else {
        empty(&mut r)?;
        let name = header["error"].as_str().unwrap_or("");
        Err(Failure::Denied(GrantError::from_server(name), name.into()))
    }
}

pub fn verify_upload(result: &Value, count: u64, digest: &str) -> Result<(), Failure> {
    let ack_len = result.get("bytes").and_then(Value::as_u64);
    let ack_sha = result.get("sha256").and_then(Value::as_str);
    if ack_len == Some(count) && ack_sha == Some(digest) {
        Ok(())
    } else {
        Err(Failure::Unknown("upload digest mismatch".into()))
    }
}

fn empty(r: &mut impl Read) -> Result<(), Failure> {
    let mut byte = [0u8; 1];
    match r.read(&mut byte) {
        Ok(0) => Ok(()),
        _ => Err(Failure::Unknown("unexpected trailing bytes".into())),
    }
}
