use super::{Delivery as Sent, *};

pub(super) fn record(d: &Due) -> (Record, Pending) {
    let s = &d.subscription;
    let p = &d.pending;
    (
        Record {
            id: s.id.clone(),
            grant_id: s.grant_id.clone(),
            locations: s.locations.clone(),
            events: s.events.clone(),
            endpoint: s.endpoint.clone(),
            keys: Keys {
                p256dh: s.keys.p256dh.clone(),
                auth: s.keys.auth.clone(),
            },
            cap_hash: s.cap_hash.clone(),
        },
        Pending {
            generation: p.generation,
            attempts: p.attempts,
            next_at: p.next_at,
        },
    )
}

pub(super) fn receipt(d: &Due, sent: Sent, max: u32) -> Receipt {
    let (outcome, attempts, next_at) = match sent {
        Sent::Ack => (Outcome::Ack, 0, 0),
        Sent::Retire => (Outcome::Retire, d.pending.attempts, 0),
        Sent::Retry { attempts, next_at } if attempts < max => (Outcome::Retry, attempts, next_at),
        Sent::Retry { attempts, .. } => (Outcome::Retire, attempts, 0),
    };
    Receipt {
        id: d.subscription.id.clone(),
        generation: d.pending.generation,
        outcome,
        attempts,
        next_at,
        record_hash: record_hash(&d.subscription),
    }
}
