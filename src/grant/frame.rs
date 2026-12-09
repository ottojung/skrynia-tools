//! Native grant framing: u32 little-endian JSON header, then raw body.
//! A definitive error carries no trailing data. Anything else is unknown.
use super::ProgramId;
use anyhow::{Result, bail};
use serde_json::Value;

pub const MAX_FRAME: usize = 16 * 1024 * 1024;
const FAIL: &str = "response failed; outcome unknown";

pub fn request(program: &str, payload: &[u8]) -> Result<Vec<u8>> {
    let framed = ProgramId::from_hex(program)?.frame(payload)?;
    if framed.len() > MAX_FRAME {
        bail!("request exceeds frame limit");
    }
    Ok(framed)
}

pub fn encode(header: &Value, body: &[u8]) -> Result<Vec<u8>> {
    let raw = serde_json::to_vec(header)?;
    let total = 4usize
        .checked_add(raw.len())
        .and_then(|n| n.checked_add(body.len()));
    let Some(total) = total.filter(|n| *n <= MAX_FRAME) else {
        bail!("request exceeds frame limit")
    };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    out.extend_from_slice(&raw);
    out.extend_from_slice(body);
    Ok(out)
}

pub fn decode_response(frame: &[u8]) -> Result<(Value, Vec<u8>)> {
    if !(4..=MAX_FRAME).contains(&frame.len()) {
        bail!("{FAIL}");
    }
    let len = u32::from_le_bytes(frame[..4].try_into()?) as usize;
    let end = 4usize.checked_add(len).filter(|n| *n <= frame.len());
    let end = end.ok_or_else(|| anyhow::anyhow!("{FAIL}"))?;
    let header: Value =
        serde_json::from_slice(&frame[4..end]).map_err(|_| anyhow::anyhow!("{FAIL}"))?;
    let object = header
        .as_object()
        .filter(|o| o.get("v") == Some(&Value::from(1)) && o.len() == 3);
    let object = object.ok_or_else(|| anyhow::anyhow!("{FAIL}"))?;
    match object.get("ok") {
        Some(Value::Bool(true)) if object.contains_key("result") => {}
        Some(Value::Bool(false)) if object.get("error").is_some_and(Value::is_string) => {}
        _ => bail!("{FAIL}"),
    }
    Ok((header, frame[end..].to_vec()))
}
