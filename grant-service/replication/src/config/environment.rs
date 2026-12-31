use super::*;

fn number(name: &str, default: u64) -> Result<u64> {
    match std::env::var(name) {
        Ok(v) => Ok(v.parse().map_err(|_| format!("invalid {name}"))?),
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(e) => Err(e.into()),
    }
}

fn required(name: &str) -> Result<String> {
    std::env::var(name).map_err(|_| format!("{name} is required with peers").into())
}

fn secret() -> Result<String> {
    let file = required("SKRYNIA_REPLICATION_SECRET_FILE")?;
    let secret = std::fs::read_to_string(file)?.trim().to_owned();
    if secret.len() < 32 || !secret.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("replication secret needs at least 32 printable characters".into());
    }
    Ok(secret)
}

impl Config {
    pub fn from_env() -> Result<Option<Self>> {
        let peers = peers(&std::env::var("SKRYNIA_REPLICATION_PEERS").unwrap_or_default())?;
        if peers.is_empty() {
            return Ok(None);
        }
        let name = required("SKRYNIA_REPLICATION_NAME")?;
        if !valid_name(&name) || peers.iter().any(|p| p.name == name) {
            return Err("invalid SKRYNIA_REPLICATION_NAME".into());
        }
        let default = Limit::default();
        let limit = Limit {
            percent: number("SKRYNIA_REPLICATION_LOG_PERCENT", default.percent)?,
            floor: number("SKRYNIA_REPLICATION_LOG_FLOOR", default.floor)?,
        };
        let poll_ms = number("SKRYNIA_REPLICATION_POLL_MS", 1000)?;
        if !(1..=10_000).contains(&poll_ms) || !(1..=100).contains(&limit.percent) {
            return Err("invalid replication limits".into());
        }
        Ok(Some(Self {
            name,
            peers,
            bind: required("SKRYNIA_REPLICATION_BIND")?.parse()?,
            secret: secret()?,
            poll_ms,
            limit,
        }))
    }
}
