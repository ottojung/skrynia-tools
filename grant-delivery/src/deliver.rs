//! One external delivery. Subscription semantics stay in the grant service;
//! this only turns a due record into a generic encrypted wake-up.
use crate::config::GrantSenderConfig;
use crate::snapshot::{Pending, Record};
use base64ct::{Base64UrlUnpadded, Encoding};
use webpush_sender::{
    Error, Result,
    clock::Clock,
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

/// Injected delivery capabilities. Bundled so one delivery cannot mix
/// capabilities from different senders.
pub struct Caps<'a, R, T, G, C> {
    pub cfg: &'a GrantSenderConfig,
    pub resolver: &'a R,
    pub transport: &'a T,
    pub rng: &'a G,
    pub clock: &'a C,
}

fn mapped<R: Resolver, T: PushTransport, G: Rng, C: Clock>(
    record: &Record,
    pending: &Pending,
    key: &VapidKey,
    caps: Caps<'_, R, T, G, C>,
) -> Result<Delivery> {
    let target = validate_url(&record.endpoint, caps.resolver)?;
    let sub = Subscription {
        endpoint: record.endpoint.clone(),
        p256dh: decode(&record.keys.p256dh, 65)?,
        auth: decode(&record.keys.auth, 16)?,
    };
    let body = encrypt(CHANGED, &sub, caps.rng)?;
    if body.is_empty() || body.len() > 4096 {
        return Err(Error::Quota);
    }
    let exp = caps.clock.now_ms() / 1000 + u64::from(caps.cfg.ttl_secs);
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
        authorization: authorization(key, &key.sign(&aud, exp, &caps.cfg.vapid_subject)?),
        ttl: caps.cfg.ttl_secs,
        topic: topic_for(&caps.cfg.topic, pending.generation, record.id.as_bytes()),
        body,
    };
    let reply = caps
        .transport
        .send(&req)
        .map_err(|_| Error::Transport("push-io"))?;
    Ok(match reply.status {
        200..=299 => Delivery::Ack,
        404 | 410 => Delivery::Retire,
        // Historical grant delivery: non-2xx responses are retryable except
        // explicit gone. Honor a provider Retry-After as a floor on the local
        // backoff; the transport already caps it. Per-sub errors are turned
        // into receipts by `deliver`.
        _ => {
            let attempts = pending.attempts.saturating_add(1);
            let delay = backoff(attempts).max(reply.retry_after_ms.unwrap_or(0));
            Delivery::Retry {
                attempts,
                next_at: caps.clock.now_ms().saturating_add(delay),
            }
        }
    })
}

/// Per-sub delivery. DNS/transport/crypto/auth/status failures never abort the
/// whole cycle: blocked endpoints retire, transient failures retry, exhausted
/// retries become explicit retire receipts at the caller.
pub fn deliver<R: Resolver, T: PushTransport, G: Rng, C: Clock>(
    record: &Record,
    pending: &Pending,
    key: &VapidKey,
    caps: Caps<'_, R, T, G, C>,
) -> Delivery {
    let now = caps.clock.now_ms();
    match mapped(record, pending, key, caps) {
        Ok(outcome) => outcome,
        Err(Error::Ssrf(_)) => Delivery::Retire,
        // Malformed snapshot material is structural; retire it.
        Err(Error::Wire(_)) => Delivery::Retire,
        // Historical contract: crypto failures (including recipient key
        // material and injected-RNG failures) are retryable, not immediate
        // retirement. DNS/transport/auth failures are likewise transient or
        // ambiguous. Exhaustion is converted to an explicit retire receipt by
        // the caller.
        Err(_) => retry(pending, now),
    }
}
