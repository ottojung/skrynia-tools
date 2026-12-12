//! Grant mutation headers: object writes carry bytes, publication names exact stored bytes.
use super::{UserToken, valid};
use anyhow::Result;
use serde_json::{Value, json};

fn keyed(
    op: &str,
    token: &str,
    key: &str,
    sha: Option<&str>,
    body: Vec<u8>,
) -> Result<(Value, Vec<u8>)> {
    valid::key(key)?;
    if let Some(sha) = sha {
        valid::sha256(sha)?;
    }
    let mut header = json!({"v": 1, "op": op, "token": token, "key": key});
    if let Some(sha) = sha {
        header["ifSha256"] = Value::from(sha);
    }
    Ok((header, body))
}

pub fn create(t: &UserToken, k: &str, b: &[u8]) -> Result<(Value, Vec<u8>)> {
    keyed("create", t.expose(), k, None, b.to_vec())
}

pub fn modify(t: &UserToken, k: &str, e: Option<&str>, b: &[u8]) -> Result<(Value, Vec<u8>)> {
    keyed("modify", t.expose(), k, e, b.to_vec())
}

pub fn delete(t: &UserToken, k: &str, e: Option<&str>) -> Result<(Value, Vec<u8>)> {
    keyed("delete", t.expose(), k, e, Vec::new())
}

pub fn publish(t: &UserToken, k: &str, sha: &str) -> Result<(Value, Vec<u8>)> {
    keyed("publish", t.expose(), k, Some(sha), Vec::new())
}

pub fn unpublish(t: &UserToken, k: &str) -> Result<(Value, Vec<u8>)> {
    keyed("unpublish", t.expose(), k, None, Vec::new())
}
