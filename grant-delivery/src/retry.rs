use super::{Delivery, Pending};

/// Bounded exponential backoff in milliseconds.
pub fn backoff(attempts: u32) -> u64 {
    let shift = attempts.saturating_sub(1).min(30);
    1000u64.saturating_mul(1u64 << shift).min(30 * 60 * 1000)
}

pub fn retry(pending: &Pending, now: u64, floor: u64) -> Delivery {
    let attempts = pending.attempts.saturating_add(1);
    Delivery::Retry {
        attempts,
        next_at: now.saturating_add(backoff(attempts).max(floor)),
    }
}
