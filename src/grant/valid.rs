//! Small client-side checks for the shared grant wire contract.
//! The service stays authoritative; these checks fail fast locally.
use anyhow::{Result, bail};

pub fn key(key: &str) -> Result<()> {
    let valid = !key.is_empty() && key.len() <= 255 && key.split('/').all(part);
    if !valid {
        bail!("invalid key");
    }
    Ok(())
}

fn part(part: &str) -> bool {
    !part.is_empty()
        && part.bytes().enumerate().all(|(i, c)| {
            c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || (i > 0 && c == b'.')
        })
}

pub fn scope(locations: &str) -> Result<()> {
    if locations.len() > 257 {
        bail!("invalid locations");
    }
    if locations == "*" || locations.is_empty() {
        return Ok(());
    }
    // A trailing slash belongs only to the prefix form `path/*`.
    match locations.strip_suffix('*') {
        Some(prefix) => key(prefix.strip_suffix('/').unwrap_or(prefix)),
        None => key(locations),
    }
}

fn lower_hex(text: &str, len: usize) -> Result<()> {
    let is_lower = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if text.len() == len && text.bytes().all(is_lower) {
        Ok(())
    } else {
        bail!("invalid identifier")
    }
}

pub fn sha256(text: &str) -> Result<()> {
    lower_hex(text, 64)
}

pub fn grant_id(text: &str) -> Result<()> {
    lower_hex(text, 32)
}

pub fn limit(limit: usize) -> Result<()> {
    if (1..=1000).contains(&limit) {
        Ok(())
    } else {
        bail!("invalid page limit")
    }
}
