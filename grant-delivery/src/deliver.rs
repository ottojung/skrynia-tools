//! Send one generic encrypted wake-up; persistence belongs to the caller.
use super::{DeliveryPolicy, Pending, Record, request, retry};
use webpush_sender::{
    Error,
    clock::Clock,
    push::{PushTransport, Rng},
    sub::Resolver,
    vapid::VapidKey,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Ack,
    Retry { attempts: u32, next_at: u64 },
    Retire,
}

/// Injected capabilities from one sender.
pub struct Caps<'a, R, T, G, C> {
    pub policy: DeliveryPolicy<'a>,
    pub resolver: &'a R,
    pub transport: &'a T,
    pub rng: &'a G,
    pub clock: &'a C,
}

/// A definite rejection of an endpoint retires it. Transient failures
/// retry; the caller persists the outcome and applies attempt limits.
pub fn deliver<R: Resolver, T: PushTransport, G: Rng, C: Clock>(
    record: &Record,
    pending: &Pending,
    key: &VapidKey,
    caps: Caps<'_, R, T, G, C>,
) -> Delivery {
    let result = request::build(record, pending, key, &caps).and_then(|req| {
        caps.transport
            .send(&req)
            .map_err(|_| Error::Transport("push-io"))
    });
    match result {
        Ok(reply) if (200..=299).contains(&reply.status) => Delivery::Ack,
        Ok(reply) if matches!(reply.status, 404 | 410) => Delivery::Retire,
        Ok(reply) => retry::retry(
            pending,
            caps.clock.now_ms(),
            reply.retry_after_ms.unwrap_or(0),
        ),
        Err(Error::Ssrf(_) | Error::Wire(_)) => Delivery::Retire,
        Err(_) => retry::retry(pending, caps.clock.now_ms(), 0),
    }
}
