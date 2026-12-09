//! Subscription operations and bounded body reads for the grant CLI.
use super::args::{need, opt};
use super::build::Triple;
use skrynia_tools::grant::{UserToken, subscribe, unsubscribe, update_subscription, vapid};
use std::collections::BTreeMap;

pub fn build(op: &str, a: &BTreeMap<String, String>) -> anyhow::Result<Triple> {
    let one =
        |built: anyhow::Result<(serde_json::Value, Vec<u8>)>| built.map(|(h, b)| (h, b, None));
    match op {
        "vapid" => one(vapid()),
        "subscribe" => {
            let token = a.get("token").map(|v| UserToken::new(v)).transpose()?;
            let events = a.get("events").map(|v| {
                v.split(',')
                    .filter(|s| !s.is_empty())
                    .map(|s| s.trim().to_string())
                    .collect::<Vec<_>>()
            });
            one(subscribe(
                token.as_ref(),
                opt(a, "capability").as_deref(),
                &need(a, "locations")?,
                events.as_deref(),
                &need(a, "endpoint-url")?,
                &need(a, "p256dh")?,
                &need(a, "auth")?,
            ))
        }
        "update-subscription" => one(update_subscription(
            &need(a, "id")?,
            &need(a, "capability")?,
            opt(a, "endpoint-url").as_deref(),
            opt(a, "p256dh").as_deref(),
            opt(a, "auth").as_deref(),
        )),
        "unsubscribe" => one(unsubscribe(&need(a, "id")?, &need(a, "capability")?)),
        _ => anyhow::bail!("unknown operation: {op}"),
    }
}

const MAX_BODY: u64 = 16 * 1024 * 1024;
pub fn read_bounded(path: &std::path::Path) -> Result<Vec<u8>, String> {
    if std::fs::metadata(path)
        .map(|m| m.len() > MAX_BODY)
        .unwrap_or(false)
    {
        return Err("file exceeds 16 MiB frame bound".into());
    }
    std::fs::read(path).map_err(|e| e.to_string())
}
