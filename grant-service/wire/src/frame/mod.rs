use serde::Serialize;
use serde_json::{Value, json};

mod decode;
pub use decode::{decode, decode_header};

/// A request header is bounded independently of object bytes.
pub const MAX_HEADER: usize = 64 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    Invalid,
    UnsupportedVersion,
    TooLarge,
}

pub fn encode(header: &impl Serialize, body: &[u8]) -> Result<Vec<u8>, FrameError> {
    let header = serde_json::to_vec(header).map_err(|_| FrameError::Invalid)?;
    let n = u32::try_from(header.len()).map_err(|_| FrameError::TooLarge)?;
    let cap = 4usize
        .checked_add(header.len())
        .and_then(|n| n.checked_add(body.len()))
        .ok_or(FrameError::TooLarge)?;
    let mut out = Vec::with_capacity(cap);
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(body);
    Ok(out)
}

pub fn success_frame(result: Value, body: &[u8]) -> Result<Vec<u8>, FrameError> {
    encode(&json!({"v":1,"ok":true,"result":result}), body)
}

pub fn error_frame(error: &str) -> Vec<u8> {
    encode(&json!({"v":1,"ok":false,"error":error}), &[]).expect("fixed-size error frame")
}
