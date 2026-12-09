//! Fail-closed guard for one disposable external Web Push acceptance send.
//!
//! This adapts the existing browser/provider gate to the shared grant
//! contract: the provider subscription is already registered by the shared
//! guest, the sender binds to that exact record, and exactly one real send is
//! allowed only with an explicit fixture. No P1/P2 path is involved.
use crate::snapshot::{Pending, PushSnapshot, Record};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const OPT_IN: &str = "GRANT_EXTERNAL_PUSH_ACCEPTANCE";
pub const SCHEMA: &str = "skrynia-grant-external-acceptance/v1";
pub const MAX_FIXTURE: usize = 16 * 1024;

/// Explicit disposable-provider fixture. It contains only hashes of the
/// subscription material, never the endpoint or keys themselves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fixture {
    pub schema: String,
    pub endpoint_sha256: String,
    pub p256dh_sha256: String,
    pub auth_sha256: String,
    pub allowed_hosts: Vec<String>,
    pub vapid_subject: String,
    pub ttl_secs: u32,
    pub topic: String,
    pub max_attempts: u32,
}

fn hex(text: &str, len: usize) -> bool {
    text.len() == len
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn host(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 253
        && !text.starts_with('.')
        && !text.ends_with('.')
        && text.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && text.parse::<std::net::IpAddr>().is_err()
        && !text.eq_ignore_ascii_case("localhost")
        && !text.to_ascii_lowercase().ends_with(".local")
}

/// Explicit opt-in only. Any other value (including "true") is not consent.
pub fn opt_in(value: Option<&str>) -> bool {
    value == Some("1")
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        out.push(char::from_digit((b >> 4) as u32, 16).expect("nibble"));
        out.push(char::from_digit((b & 15) as u32, 16).expect("nibble"));
    }
    out
}

pub fn valid_fixture(f: &Fixture) -> bool {
    f.schema == SCHEMA
        && hex(&f.endpoint_sha256, 64)
        && hex(&f.p256dh_sha256, 64)
        && hex(&f.auth_sha256, 64)
        && !f.allowed_hosts.is_empty()
        && f.allowed_hosts.len() <= 8
        && f.allowed_hosts
            .iter()
            .all(|h| host(h) && h == &h.to_ascii_lowercase())
        && f.vapid_subject.starts_with("mailto:")
        && f.vapid_subject.len() <= 256
        && !f
            .vapid_subject
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b == b'"' || b == b'\\')
        && (1..=86_400).contains(&f.ttl_secs)
        && hex(&f.topic, 32)
        && (1..=100).contains(&f.max_attempts)
}

pub fn parse_fixture(bytes: &[u8]) -> webpush_sender::Result<Fixture> {
    if bytes.len() > MAX_FIXTURE {
        return Err(webpush_sender::Error::Wire("external-fixture-size"));
    }
    let fixture: Fixture = serde_json::from_slice(bytes)
        .map_err(|_| webpush_sender::Error::Wire("external-fixture"))?;
    if !valid_fixture(&fixture) {
        return Err(webpush_sender::Error::Wire("external-fixture-invalid"));
    }
    Ok(fixture)
}

fn endpoint_host(endpoint: &str) -> Option<&str> {
    let rest = endpoint.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('@') || authority.contains('[') {
        return None;
    }
    match authority.rsplit_once(':') {
        Some((h, port)) if port.parse::<u16>().is_ok() => Some(h),
        Some(_) => None,
        None => Some(authority),
    }
}

/// Bind the fixture to the single due shared-guest wake. Zero or multiple due
/// entries, or any identity mismatch, fail closed before any network call.
pub fn due_record(
    snapshot: &PushSnapshot,
    fixture: &Fixture,
    now_ms: u64,
) -> webpush_sender::Result<(String, Pending, Record)> {
    let due: Vec<_> = snapshot
        .outbox
        .iter()
        .filter(|(_, p)| p.next_at <= now_ms)
        .collect();
    if due.len() != 1 {
        return Err(webpush_sender::Error::Config("external-due-count"));
    }
    let (id, pending) = due[0];
    let record = snapshot
        .subscriptions
        .get(id)
        .ok_or(webpush_sender::Error::Config("external-record-missing"))?;
    if sha256_hex(record.endpoint.as_bytes()) != fixture.endpoint_sha256
        || sha256_hex(record.keys.p256dh.as_bytes()) != fixture.p256dh_sha256
        || sha256_hex(record.keys.auth.as_bytes()) != fixture.auth_sha256
    {
        return Err(webpush_sender::Error::Config("external-record-mismatch"));
    }
    let host = endpoint_host(&record.endpoint)
        .ok_or(webpush_sender::Error::Config("external-endpoint"))?;
    if !fixture
        .allowed_hosts
        .iter()
        .any(|h| h.eq_ignore_ascii_case(host))
    {
        return Err(webpush_sender::Error::Config("external-host"));
    }
    Ok((id.clone(), pending.clone(), record.clone()))
}
