//! One external delivery. Subscription semantics stay in the grant service;
//! this only turns a due record into a generic encrypted wake-up.
use crate::config::GrantSenderConfig;
use crate::snapshot::{Pending, Record};
use base64ct::{Base64UrlUnpadded, Encoding};
use webpush_sender::{
    Error, Result,
    pump::Clock,
    push::{PushRequest, PushTransport, Rng, encrypt, topic_for},
    sub::{Resolver, Subscription, validate_url},
    vapid::{VapidKey, authorization},
};

pub const CHANGED: &[u8] = b"changed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Ack,
    Retry { attempts: u32, next_at: u64 },
    Retire,
}

/// Historical bounded exponential backoff (10cbf0d5 `push/delivery/retry.rs`).
pub fn backoff(attempts: u32) -> u64 {
    let shift = attempts.saturating_sub(1).min(30);
    1000u64.saturating_mul(1u64 << shift).min(30 * 60 * 1000)
}

fn decode(text: &str, expect: usize) -> Result<Vec<u8>> {
    let bytes = Base64UrlUnpadded::decode_vec(text).map_err(|_| Error::Crypto("key-b64"))?;
    if bytes.len() != expect {
        return Err(Error::Crypto("key-len"));
    }
    Ok(bytes)
}

fn retry(pending: &Pending, now: u64) -> Delivery {
    let attempts = pending.attempts.saturating_add(1);
    Delivery::Retry {
        attempts,
        next_at: now.saturating_add(backoff(attempts)),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn deliver(
    record: &Record,
    pending: &Pending,
    key: &VapidKey,
    cfg: &GrantSenderConfig,
    resolver: &impl Resolver,
    transport: &impl PushTransport,
    rng: &impl Rng,
    clock: &impl Clock,
) -> Result<Delivery> {
    let target = validate_url(&record.endpoint, resolver)?;
    let sub = Subscription {
        endpoint: record.endpoint.clone(),
        p256dh: decode(&record.keys.p256dh, 65)?,
        auth: decode(&record.keys.auth, 16)?,
    };
    let body = encrypt(CHANGED, &sub, rng)?;
    if body.is_empty() || body.len() > 4096 {
        return Err(Error::Quota);
    }
    let exp = clock.now_ms() / 1000 + u64::from(cfg.ttl_secs);
    let aud = if target.port == 443 {
        format!("https://{}", target.host)
    } else {
        format!("https://{}:{}", target.host, target.port)
    };
    let req = PushRequest {
        host: target.host.clone(),
        ip: target.ip,
        port: target.port,
        path: target.path.clone(),
        authorization: authorization(key, &key.sign(&aud, exp, &cfg.vapid_subject)?),
        ttl: cfg.ttl_secs,
        topic: topic_for(&cfg.topic, pending.generation, record.id.as_bytes()),
        body,
    };
    let reply = match transport.send(&req) {
        Ok(reply) => reply,
        Err(_) => return Ok(retry(pending, clock.now_ms())),
    };
    Ok(match reply.status {
        200..=299 => Delivery::Ack,
        404 | 410 => Delivery::Retire,
        401 | 403 => return Err(Error::Auth("push")),
        429 | 500..=599 => retry(pending, clock.now_ms()),
        _ => Delivery::Retire,
    })
}
