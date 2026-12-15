use crate::config::GrantSenderConfig;
use crate::deliver::{Caps, Delivery, deliver};
use crate::receipt::{Outcome, Receipt, record_hash};
use crate::snapshot::{Pending, PushSnapshot, Record, parse};
use crate::store::{Lock, ReceiptStore, write_receipt};
use crate::vapid::key;
use std::fs;
use webpush_sender::{
    Result,
    clock::Clock,
    push::{PushTransport, Rng},
    sub::Resolver,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub due: usize,
    pub acked: usize,
    pub retried: usize,
    pub retired: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Applied {
    Ignored,
    Acked,
    Retried,
    Retired(String),
}

/// Fold one receipt into an in-memory snapshot. The authoritative equivalent
/// runs in the grant service (`PushState::apply_receipt`); this copy exists so
/// the sender never re-delivers something it already recorded.
pub fn apply(snapshot: &mut PushSnapshot, receipt: &Receipt, max_attempts: u32) -> Applied {
    let Some(pending) = snapshot.outbox.get(&receipt.id) else {
        return Applied::Ignored;
    };
    let Some(sub) = snapshot.subscriptions.get(&receipt.id) else {
        return Applied::Ignored;
    };
    if pending.generation != receipt.generation
        || record_hash(
            &sub.endpoint,
            &sub.keys.p256dh,
            &sub.keys.auth,
            &sub.cap_hash,
        ) != receipt.record_hash
    {
        return Applied::Ignored;
    }
    match receipt.outcome {
        Outcome::Ack => {
            snapshot.outbox.remove(&receipt.id);
            Applied::Acked
        }
        Outcome::Retire => retire(snapshot, &receipt.id),
        Outcome::Retry if receipt.attempts >= max_attempts => retire(snapshot, &receipt.id),
        Outcome::Retry => {
            if receipt.attempts <= pending.attempts {
                return Applied::Ignored;
            }
            let entry = snapshot.outbox.get_mut(&receipt.id).expect("checked");
            entry.attempts = receipt.attempts;
            entry.next_at = receipt.next_at;
            Applied::Retried
        }
    }
}

fn retire(snapshot: &mut PushSnapshot, id: &str) -> Applied {
    snapshot.outbox.remove(id);
    snapshot.subscriptions.remove(id);
    Applied::Retired(id.to_owned())
}

/// Due entries, oldest deadline first, bounded by the caller.
pub fn due(
    snapshot: &PushSnapshot,
    now: u64,
    limit: usize,
) -> Vec<(String, Pending, Option<Record>)> {
    let mut ready: Vec<_> = snapshot
        .outbox
        .iter()
        .filter(|(_, p)| p.next_at <= now)
        .map(|(id, p)| (id.clone(), p.clone()))
        .collect();
    ready.sort_by(|a, b| (a.1.next_at, &a.0).cmp(&(b.1.next_at, &b.0)));
    ready
        .into_iter()
        .take(limit)
        .map(|(id, p)| {
            let record = snapshot.subscriptions.get(&id).cloned();
            (id, p, record)
        })
        .collect()
}

pub struct Sender<'a, R, T, G, C> {
    pub cfg: &'a GrantSenderConfig,
    pub resolver: &'a R,
    pub transport: &'a T,
    pub rng: &'a G,
    pub clock: &'a C,
}

impl<R: Resolver, T: PushTransport, G: Rng, C: Clock> Sender<'_, R, T, G, C> {
    /// One bounded cycle. Receipts are appended only; the grant service
    /// applies and removes them in its own durable transaction.
    pub fn run_once(&self, store: &ReceiptStore) -> Result<Report> {
        let _lock = Lock::acquire(store.dir())?;
        let bytes = fs::read(&self.cfg.push_state)
            .map_err(|_| webpush_sender::Error::Config("grant-state-io"))?;
        let mut snap = parse(&bytes)?;
        let vapid = snap
            .vapid
            .clone()
            .ok_or(webpush_sender::Error::Config("grant-vapid-missing"))?;
        let key = key(&vapid)?;
        for (_, receipt) in store.list()? {
            let _ = apply(&mut snap, &receipt, self.cfg.max_attempts);
        }
        let mut report = Report::default();
        for (id, pending, record) in due(&snap, self.clock.now_ms(), self.cfg.batch) {
            let Some(record) = record else { continue };
            report.due += 1;
            let hash = record_hash(
                &record.endpoint,
                &record.keys.p256dh,
                &record.keys.auth,
                &record.cap_hash,
            );
            let outcome = deliver(
                &record,
                &pending,
                &key,
                Caps {
                    policy: self.cfg.policy(),
                    resolver: self.resolver,
                    transport: self.transport,
                    rng: self.rng,
                    clock: self.clock,
                },
            );
            let (receipt, applied) = match outcome {
                Delivery::Ack => (
                    Receipt {
                        id,
                        generation: pending.generation,
                        outcome: Outcome::Ack,
                        attempts: 0,
                        next_at: 0,
                        record_hash: hash,
                    },
                    Applied::Acked,
                ),
                Delivery::Retry { attempts, .. } if attempts >= self.cfg.max_attempts => (
                    // The guest ignores exhausted retry receipts; make retirement explicit.
                    Receipt {
                        id,
                        generation: pending.generation,
                        outcome: Outcome::Retire,
                        attempts,
                        next_at: 0,
                        record_hash: hash,
                    },
                    Applied::Retired(String::new()),
                ),
                Delivery::Retry { attempts, next_at } => (
                    Receipt {
                        id,
                        generation: pending.generation,
                        outcome: Outcome::Retry,
                        attempts,
                        next_at,
                        record_hash: hash,
                    },
                    Applied::Retried,
                ),
                Delivery::Retire => (
                    Receipt {
                        id,
                        generation: pending.generation,
                        outcome: Outcome::Retire,
                        attempts: pending.attempts,
                        next_at: 0,
                        record_hash: hash,
                    },
                    Applied::Retired(String::new()),
                ),
            };
            write_receipt(store.dir(), &receipt)?;
            match applied {
                Applied::Acked => report.acked += 1,
                Applied::Retried => report.retried += 1,
                Applied::Retired(_) => report.retired += 1,
                Applied::Ignored => {}
            }
        }
        Ok(report)
    }
}
