//! Named publication FFI uses four i64 arguments and an i64 result length.
use serde_json::{Value, json};
pub const OK: u32 = 0;
pub const INVALID_PATH: u32 = 2;
pub const INVALID_SOURCE: u32 = 3;
pub const DEST_CONFLICT: u32 = 4;
pub const IO_ERROR: u32 = 5;
pub const INTERNAL: u32 = 6;

pub fn decode(body: &[u8]) -> Option<[u64; 4]> {
    if body.len() != 38 || body[..2] != [1, 4] {
        return None;
    }
    let mut args = [0; 4];
    for (arg, chunk) in args.iter_mut().zip(body[2..].as_chunks::<9>().0.iter()) {
        if chunk[0] != 0x40 {
            return None;
        }
        *arg = u64::from_le_bytes(chunk[1..].try_into().ok()?);
    }
    Some(args)
}
pub fn encode(length: i64) -> Vec<u8> {
    let mut out = vec![1, 1, 0x40];
    out.extend(length.to_le_bytes());
    out
}
pub fn syscalls_list() -> Value {
    json!({"functions":[
        {"name":"publish","params":["i64","i64","i64","i64"],"results":["i64"]},
        {"name":"unpublish","params":["i64","i64","i64","i64"],"results":["i64"]}
    ]})
}
