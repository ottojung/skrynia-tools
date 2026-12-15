use serde_json::{Value, json};

pub(super) fn discover() -> Value {
    json!({"functions":[
        {"name":"sql_batch","params":["i64","i64","i64","i64"],"results":["i64"]},
        {"name":"sql_publication","params":["i64","i64","i64","i64"],"results":["i64"]}
    ]})
}
pub(super) fn decode(body: &[u8]) -> Result<[u64; 4], ()> {
    if body.len() != 38 || body[..2] != [1, 4] {
        return Err(());
    }
    let mut args = [0; 4];
    for (arg, chunk) in args.iter_mut().zip(body[2..].chunks_exact(9)) {
        if chunk[0] != 0x40 {
            return Err(());
        }
        *arg = u64::from_le_bytes(chunk[1..].try_into().map_err(|_| ())?);
    }
    Ok(args)
}
pub(super) fn encode(value: i64) -> Vec<u8> {
    let mut result = vec![1, 1, 0x40];
    result.extend_from_slice(&value.to_le_bytes());
    result
}
