//! Push subscription headers over the same ordinary grant wire.
use super::{UserToken, valid};
use anyhow::Result;
use serde_json::{Value, json};

pub fn vapid() -> Result<(Value, Vec<u8>)> {
    Ok((json!({"v": 1, "op": "vapid"}), Vec::new()))
}

pub fn subscribe(
    token: Option<&UserToken>,
    capability: Option<&str>,
    locations: &str,
    events: Option<&[String]>,
    endpoint: &str,
    p256dh: &str,
    auth: &str,
) -> Result<(Value, Vec<u8>)> {
    valid::scope(locations)?;
    if endpoint.is_empty() {
        anyhow::bail!("endpoint is required");
    }
    let mut h = json!({"v": 1, "op": "subscribe", "locations": locations,
        "endpoint": endpoint, "keys": {"p256dh": p256dh, "auth": auth}});
    if let Some(t) = token {
        h["token"] = Value::from(t.expose());
    }
    if let Some(c) = capability {
        h["capability"] = Value::from(c);
    }
    if let Some(e) = events {
        h["events"] = json!(e);
    }
    Ok((h, Vec::new()))
}
