use super::{Config, Error, MAX_KEY, MAX_PAYLOAD, Result};

/// Exact-key grammar shared with `sub::scope::valid_exact_key` (duplicated to
/// avoid a config->sub import cycle). Mirrors P1 `valid_key`.
fn valid_exact_key(key: &[u8]) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY
        && key.split(|&b| b == b'/').all(|part| {
            !part.is_empty()
                && part.iter().enumerate().all(|(i, c)| {
                    c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-' || (i > 0 && *c == b'.')
                })
        })
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        if self.key.is_empty() || self.key.len() > MAX_KEY {
            return Err(Error::Config("key"));
        }
        // Exact object keys only, mirroring P1
        // `native-service/.../appdata/path.rs::valid_key`. A wildcard `*`,
        // prefix/empty segment (`/a`, `a/`, `a//b`), leading-dot segment,
        // control, DEL 0x7f, or any byte outside `[A-Za-z0-9_.-]` fails
        // closed here so it can never be presented to P1.
        if !valid_exact_key(&self.key) {
            return Err(Error::Config("key-bytes"));
        }
        if self.max_payload == 0 || self.max_payload > MAX_PAYLOAD {
            return Err(Error::Config("payload"));
        }
        if self.max_attempts == 0 || self.max_attempts > 5 {
            return Err(Error::Config("attempts"));
        }
        // Bounded so a malicious config cannot request an unbounded sleep.
        if self.base_backoff_ms == 0
            || self.max_backoff_ms < self.base_backoff_ms
            || self.max_backoff_ms > 300_000
        {
            return Err(Error::Config("backoff"));
        }
        // RFC 8292 §2: VAPID `exp` may be at most 24 hours in the future.
        if self.ttl_secs == 0 || self.ttl_secs > 86_400 {
            return Err(Error::Config("ttl"));
        }
        let sub = &self.vapid_sub;
        if !sub.starts_with("mailto:")
            || sub.len() > 254
            || sub
                .bytes()
                .any(|b| b < 0x20 || b == 0x7f || b == b'"' || b == b'\\')
        {
            return Err(Error::Config("sub"));
        }
        Ok(())
    }
}
