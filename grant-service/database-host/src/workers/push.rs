use super::{Config, Error};

pub type Push = Option<(Config, u64)>;

fn setting(name: &str, default: u64) -> Result<u64, Error> {
    match std::env::var(name) {
        Ok(value) => Ok(value.parse()?),
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(e) => Err(e.into()),
    }
}

/// The sender's configuration and poll interval, or None if disabled.
pub fn configuration() -> Result<Push, Error> {
    let subject = std::env::var("SKRYNIA_PUSH_SUBJECT")?;
    if subject == "disabled" {
        return Ok(None);
    }
    let topic = hex::decode(std::env::var("SKRYNIA_PUSH_TOPIC_HEX")?)?
        .try_into()
        .map_err(|_| "push topic must have 16 bytes")?;
    let cfg = Config {
        vapid_subject: subject,
        topic,
        ttl_secs: setting("SKRYNIA_PUSH_TTL", 3600)?.try_into()?,
        max_attempts: setting("SKRYNIA_PUSH_MAX_ATTEMPTS", 10)?.try_into()?,
        batch: setting("SKRYNIA_PUSH_BATCH", 100)?.try_into()?,
    };
    let poll = setting("SKRYNIA_PUSH_POLL_MS", 1000)?;
    if !cfg.validate() || poll == 0 {
        return Err("invalid push configuration".into());
    }
    Ok(Some((cfg, poll)))
}
