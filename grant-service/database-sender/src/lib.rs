//! Operator-only delivery from the SQLite outbox. No snapshot or receipt files.
use grant_delivery::{
    Caps, Delivery as Sent, DeliveryPolicy, Keys, Pending, Record, Vapid, deliver, vapid_key,
};
use skrynia_grant_database::{Delivery, Executor, Metadata};
use skrynia_grant_push::{Outcome, Receipt, record_hash};
use webpush_sender::{
    clock::Clock,
    push::{PushTransport, Rng},
    sub::Resolver,
};

pub struct Config {
    pub vapid_subject: String,
    pub ttl_secs: u32,
    pub topic: [u8; 16],
    pub max_attempts: u32,
    pub batch: usize,
}

impl Config {
    pub fn validate(&self) -> bool {
        !self.vapid_subject.is_empty()
            && (1..=86_400).contains(&self.ttl_secs)
            && (1..=100).contains(&self.max_attempts)
            && (1..=1000).contains(&self.batch)
    }
}

#[derive(Debug)]
pub enum Error {
    Configuration,
    Database(skrynia_grant_database::Error),
    WebPush(webpush_sender::Error),
}
impl From<skrynia_grant_database::Error> for Error {
    fn from(value: skrynia_grant_database::Error) -> Self {
        Self::Database(value)
    }
}
impl From<webpush_sender::Error> for Error {
    fn from(value: webpush_sender::Error) -> Self {
        Self::WebPush(value)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub due: usize,
    pub acked: usize,
    pub retried: usize,
    pub retired: usize,
    pub stale: usize,
}

pub struct Sender<'a, E, R, T, G, C> {
    pub metadata: &'a Metadata<E>,
    pub cfg: &'a Config,
    pub resolver: &'a R,
    pub transport: &'a T,
    pub rng: &'a G,
    pub clock: &'a C,
}

fn record(d: &Delivery) -> (Record, Pending) {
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

fn receipt(d: &Delivery, sent: Sent, max: u32) -> Receipt {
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

impl<E: Executor, R: Resolver, T: PushTransport, G: Rng, C: Clock> Sender<'_, E, R, T, G, C> {
    /// At-least-once generic wakeups: a process crash after delivery but
    /// before committing the receipt can cause a duplicate, never a lost
    /// newer generation. Run one operator sender per database.
    pub fn run_once(&self) -> Result<Report, Error> {
        if !self.cfg.validate() {
            return Err(Error::Configuration);
        }
        let v = self.metadata.local_vapid()?;
        let key = vapid_key(&Vapid {
            private_key: v.private_key,
            public_key: v.public_key,
        })?;
        let mut report = Report::default();
        for d in self.metadata.due(self.clock.now_ms(), self.cfg.batch)? {
            report.due += 1;
            let (record, pending) = record(&d);
            // No transaction or lock survives the due query.
            let sent = deliver(
                &record,
                &pending,
                &key,
                Caps {
                    policy: DeliveryPolicy {
                        vapid_subject: &self.cfg.vapid_subject,
                        ttl_secs: self.cfg.ttl_secs,
                        topic: &self.cfg.topic,
                    },
                    resolver: self.resolver,
                    transport: self.transport,
                    rng: self.rng,
                    clock: self.clock,
                },
            );
            let receipt = receipt(&d, sent, self.cfg.max_attempts);
            if !self.metadata.apply_receipt(&receipt)? {
                report.stale += 1;
                continue;
            }
            match receipt.outcome {
                Outcome::Ack => report.acked += 1,
                Outcome::Retry => report.retried += 1,
                Outcome::Retire => report.retired += 1,
            }
        }
        Ok(report)
    }
}

pub mod production;
