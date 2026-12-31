use super::convert::{receipt, record};
use super::*;

pub struct Sender<'a, E, R, T, G, C> {
    pub metadata: &'a Metadata<E>,
    pub cfg: &'a Config,
    pub resolver: &'a R,
    pub transport: &'a T,
    pub rng: &'a G,
    pub clock: &'a C,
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
            let sent = deliver(&record, &pending, &key, self.caps());
            let receipt = receipt(&d, sent, self.cfg.max_attempts);
            if self.metadata.apply_receipt(&receipt)? {
                report.count(receipt.outcome);
            } else {
                report.stale += 1;
            }
        }
        Ok(report)
    }

    fn caps(&self) -> Caps<'_, R, T, G, C> {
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
        }
    }
}
