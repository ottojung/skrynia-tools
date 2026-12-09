//! Read-only grant request headers; reads never carry a body.
use super::{UserToken, valid};
use anyhow::Result;
use serde_json::{Value, json};

pub fn get(key: &str) -> Result<(Value, Vec<u8>)> {
    valid::key(key)?;
    Ok((json!({"v": 1, "op": "get", "key": key}), Vec::new()))
}

pub fn head(key: &str) -> Result<(Value, Vec<u8>)> {
    valid::key(key)?;
    Ok((json!({"v": 1, "op": "head", "key": key}), Vec::new()))
}

pub fn list(
    t: &UserToken,
    l: &str,
    limit: Option<usize>,
    after: Option<&str>,
) -> Result<(Value, Vec<u8>)> {
    valid::scope(l)?;
    let limit = limit.unwrap_or(1000);
    valid::limit(limit)?;
    if let Some(cursor) = after {
        valid::key(cursor)?;
    }
    let mut header =
        json!({"v": 1, "op": "list", "token": t.expose(), "locations": l, "limit": limit});
    if let Some(cursor) = after {
        header["after"] = Value::from(cursor);
    }
    Ok((header, Vec::new()))
}

pub fn inspect(t: &UserToken, id: &str) -> Result<(Value, Vec<u8>)> {
    valid::grant_id(id)?;
    Ok((
        json!({"v": 1, "op": "inspect", "token": t.expose(), "id": id}),
        Vec::new(),
    ))
}

#[cfg(test)]
mod tests {
    use super::{get, head};
    #[test]
    fn readers_reject_bad_keys() {
        assert!(get("").is_err());
        assert!(get(&"k".repeat(256)).is_err());
        assert!(head("a/b").is_ok());
    }
}
