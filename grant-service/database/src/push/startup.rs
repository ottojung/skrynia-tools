use super::*;

impl<E: Executor> Metadata<E> {
    /// Trusted local startup, never a public request operation.
    pub fn startup_push(&self, config: PushConfig, random: &mut impl Random) -> Result<()> {
        let bounded = |n: usize| (1..=1_000_000).contains(&n);
        if !bounded(config.max_subscriptions) || !bounded(config.max_outbox) {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Write);
        if self.vapid_row()?.iter().all(|c| matches!(c, Cell::Null)) {
            let keys = Vapid::generate(random).map_err(|_| Error::Database)?;
            p.change("UPDATE push_config SET vapid_private=?1,vapid_public=?2 WHERE singleton=1 AND vapid_private IS NULL AND vapid_public IS NULL",vec![cell(keys.private_key),cell(keys.public_key)],Error::Database);
        } else if !self.local_vapid()?.validate() {
            return Err(Error::Database);
        }
        p.change(
            "UPDATE push_config SET max_subscriptions=?1,max_outbox=?2 WHERE singleton=1",
            vec![
                Cell::Integer(config.max_subscriptions as i64),
                Cell::Integer(config.max_outbox as i64),
            ],
            Error::Database,
        );
        p.run(&self.executor)?;
        Ok(())
    }
}
