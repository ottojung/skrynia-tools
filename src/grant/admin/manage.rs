use super::valid;
use anyhow::Result;
use serde_json::{Value, json};

pub fn update_subscription(
    id: &str,
    capability: &str,
    endpoint: Option<&str>,
    p256dh: Option<&str>,
    auth: Option<&str>,
) -> Result<(Value, Vec<u8>)> {
    valid::grant_id(id)?;
    if endpoint.is_none() && p256dh.is_none() && auth.is_none() {
        anyhow::bail!("update requires endpoint or keys");
    }
    let mut h = json!({"v": 1, "op": "updateSubscription", "id": id, "capability": capability});
    if let Some(e) = endpoint {
        h["endpoint"] = Value::from(e);
    }
    match (p256dh, auth) {
        (Some(p), Some(a)) => h["keys"] = json!({"p256dh": p, "auth": a}),
        (None, None) => {}
        _ => anyhow::bail!("both p256dh and auth are required"),
    }
    Ok((h, Vec::new()))
}

pub fn unsubscribe(id: &str, capability: &str) -> Result<(Value, Vec<u8>)> {
    valid::grant_id(id)?;
    Ok((
        json!({"v": 1, "op": "unsubscribe", "id": id, "capability": capability}),
        Vec::new(),
    ))
}
