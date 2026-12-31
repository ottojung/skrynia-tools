use super::{FrameError, MAX_HEADER};
use crate::Request;
use serde_json::Value;

/// Decode only the JSON header. Body bytes are deliberately not required, so
/// a caller can stream them elsewhere under bounded memory.
pub fn decode_header(raw: &[u8]) -> Result<Request, FrameError> {
    if raw.len() > MAX_HEADER {
        return Err(FrameError::TooLarge);
    }
    let mut header: Value = serde_json::from_slice(raw).map_err(|_| FrameError::Invalid)?;
    let map = header.as_object_mut().ok_or(FrameError::Invalid)?;
    match map.remove("v") {
        Some(v) if v.as_u64() == Some(1) => (),
        _ => return Err(FrameError::UnsupportedVersion),
    }
    serde_json::from_value(header).map_err(|_| FrameError::Invalid)
}

pub fn decode(input: &[u8]) -> Result<(Request, &[u8]), FrameError> {
    let prefix: [u8; 4] = input
        .get(..4)
        .ok_or(FrameError::Invalid)?
        .try_into()
        .map_err(|_| FrameError::Invalid)?;
    let end = 4usize
        .checked_add(u32::from_le_bytes(prefix) as usize)
        .ok_or(FrameError::TooLarge)?;
    let raw = input.get(4..end).ok_or(FrameError::Invalid)?;
    let req = decode_header(raw)?;
    let body = &input[end..];
    if !body.is_empty() && !req.has_object_body() {
        return Err(FrameError::Invalid);
    }
    Ok((req, body))
}
