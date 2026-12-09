//! Native grant framing: u32 little-endian JSON header, then raw body.
//! A definitive error carries no trailing data. Anything else is unknown.
use super::ProgramId;
use anyhow::{Result, bail};
use serde_json::Value;

pub const MAX_FRAME: usize = 16 * 1024 * 1024;

pub fn request(program: &str, payload: &[u8]) -> Result<Vec<u8>> {
    let framed = ProgramId::from_hex(program)?.frame(payload)?;
    if framed.len() > MAX_FRAME {
        bail!("request exceeds frame limit");
    }
    Ok(framed)
}

pub fn encode(header: &Value, body: &[u8]) -> Result<Vec<u8>> {
    let raw = serde_json::to_vec(header)?;
    if raw.len() > MAX_FRAME - 4 - body.len() {
        bail!("request exceeds frame limit");
    }
    let mut out = Vec::with_capacity(4 + raw.len() + body.len());
    out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    out.extend_from_slice(&raw);
    out.extend_from_slice(body);
    Ok(out)
}

pub fn decode_response(frame: &[u8]) -> Result<(Value, Vec<u8>)> {
    if frame.len() < 4 || frame.len() > MAX_FRAME {
        bail!("response failed; outcome unknown");
    }
    let end = 4 + u32::from_le_bytes(frame[..4].try_into()?) as usize;
    if end > frame.len() {
        bail!("response failed; outcome unknown");
    }
    let header: Value = serde_json::from_slice(&frame[4..end])?;
    if header.get("v") != Some(&Value::from(1)) || header.get("ok").is_none() {
        bail!("response failed; outcome unknown");
    }
    Ok((header, frame[end..].to_vec()))
}

#[cfg(test)]
mod tests {
    use super::{decode_response, encode};
    use serde_json::json;
    #[test]
    fn frames_round_trip_and_reject_foreign_versions() {
        let header = json!({"v": 1, "ok": true, "result": null});
        let (head, body) = decode_response(&encode(&header, b"data").unwrap()).unwrap();
        assert_eq!((head, body), (header, b"data".to_vec()));
        let bad = encode(&json!({"v": 2, "ok": true}), &[]).unwrap();
        assert!(decode_response(&bad).is_err());
    }
}
