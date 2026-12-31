use super::*;
use skrynia_grant_push::{
    Keys, Outcome, Pending, PushConfig, Receipt, Registration, SubscribeResult, Subscription,
    Vapid, normalize_events, parse_endpoint, record_hash, valid_keys,
};

mod due;
mod events;
mod receipt;
mod startup;
mod subscribe;
mod update;
mod vapid;

pub use due::Delivery;
use due::{DELIVERY_SELECT, delivery};

fn optional(s: Option<&str>) -> Cell {
    s.map(cell).unwrap_or(Cell::Null)
}

fn require_capability(p: &mut Plan, id: &str, cap: &str) {
    p.require(
        "SELECT 1 FROM subscriptions WHERE id=?1",
        vec![cell(id)],
        Error::Push("not_found"),
    );
    p.require(
        "SELECT 1 FROM subscriptions WHERE id=?1 AND cap_hash=?2",
        vec![cell(id), cell(digest(cap.as_bytes()))],
        Error::Push("invalid_capability"),
    );
}

impl<E: Executor> Metadata<E> {
    pub fn unsubscribe(&self, id: &str, cap: &str) -> Result<()> {
        let mut p = Plan::new(Mode::Write);
        require_capability(&mut p, id, cap);
        p.change(
            "DELETE FROM subscriptions WHERE id=?1",
            vec![cell(id)],
            Error::Database,
        );
        p.run(&self.executor)?;
        Ok(())
    }
}
