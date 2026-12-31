use super::events::events;
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    pub subscription: Subscription,
    pub pending: Pending,
}

pub(super) const DELIVERY_SELECT: &str = "SELECT s.id,s.grant_id,s.scope,s.events,s.endpoint,s.p256dh,s.auth,s.cap_hash,o.generation,o.attempts,o.next_at FROM subscriptions s JOIN outbox o ON o.subscription=s.id";
pub(super) fn delivery(row: &[Cell]) -> Result<Delivery> {
    Ok(Delivery {
        subscription: Subscription {
            id: text(&row[0])?,
            grant_id: text(&row[1])?,
            locations: text(&row[2])?,
            events: events(number(&row[3])?)?,
            endpoint: text(&row[4])?,
            keys: Keys {
                p256dh: text(&row[5])?,
                auth: text(&row[6])?,
            },
            cap_hash: text(&row[7])?,
        },
        pending: Pending {
            generation: number(&row[8])?,
            attempts: u32::try_from(number(&row[9])?).map_err(|_| Error::Database)?,
            next_at: number(&row[10])?,
        },
    })
}

impl<E: Executor> Metadata<E> {
    /// Private sender view. Network delivery happens outside transactions.
    pub fn due(&self, now: u64, limit: usize) -> Result<Vec<Delivery>> {
        if !(1..=1000).contains(&limit) {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Read);
        p.output_capacity(skrynia_sqlite_provider::MAX_FRAME);
        p.add(
            &format!("{DELIVERY_SELECT} WHERE o.next_at<=?1 ORDER BY o.next_at,s.id LIMIT ?2"),
            vec![
                Cell::Integer(i64::try_from(now).map_err(|_| Error::Database)?),
                Cell::Integer(limit as i64),
            ],
        );
        let r = p.run(&self.executor)?;
        r[0].rows.iter().map(|row| delivery(row)).collect()
    }
}
