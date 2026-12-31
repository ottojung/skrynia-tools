use super::*;
use skrynia_grant_model::Error as D;
use skrynia_grant_push::{
    Keys, Outcome, Pending, PushConfig, Receipt, SubscribeResult, Subscription, Vapid,
    normalize_events, parse_endpoint, record_hash, valid_keys,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    pub subscription: Subscription,
    pub pending: Pending,
}

fn event_bits(events: Option<Vec<String>>) -> Result<i64> {
    let events = normalize_events(events).map_err(Error::Push)?;
    Ok(events
        .iter()
        .map(|e| match e.as_str() {
            "create" => 1,
            "replace" => 2,
            "delete" => 4,
            _ => 0,
        })
        .sum())
}
fn events(bits: u64) -> Result<Vec<String>> {
    if !(1..=7).contains(&bits) {
        return Err(Error::Database);
    }
    Ok([(1, "create"), (2, "replace"), (4, "delete")]
        .into_iter()
        .filter(|(b, _)| bits & b != 0)
        .map(|(_, s)| s.to_owned())
        .collect())
}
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
const DELIVERY_SELECT: &str = "SELECT s.id,s.grant_id,s.scope,s.events,s.endpoint,s.p256dh,s.auth,s.cap_hash,o.generation,o.attempts,o.next_at FROM subscriptions s JOIN outbox o ON o.subscription=s.id";
fn delivery(row: &[Cell]) -> Result<Delivery> {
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
    /// Trusted local startup, never a public request operation.
    pub fn startup_push(&self, config: PushConfig, random: &mut impl Random) -> Result<()> {
        if !(1..=1_000_000).contains(&config.max_subscriptions)
            || !(1..=1_000_000).contains(&config.max_outbox)
        {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Read);
        p.add(
            "SELECT vapid_private,vapid_public FROM push_config WHERE singleton=1",
            vec![],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[0].rows.as_slice() else {
            return Err(Error::Database);
        };
        let keys = match (&row[0], &row[1]) {
            (Cell::Null, Cell::Null) => Some(Vapid::generate(random).map_err(|_| Error::Database)?),
            (Cell::Text(private), Cell::Text(public)) => {
                if !(Vapid {
                    private_key: private.clone(),
                    public_key: public.clone(),
                })
                .validate()
                {
                    return Err(Error::Database);
                }
                None
            }
            _ => return Err(Error::Database),
        };
        let mut p = Plan::new(Mode::Write);
        if let Some(keys) = keys {
            p.change("UPDATE push_config SET vapid_private=?1,vapid_public=?2 WHERE singleton=1 AND vapid_private IS NULL AND vapid_public IS NULL",vec![cell(keys.private_key),cell(keys.public_key)],Error::Database);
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
    pub fn local_vapid(&self) -> Result<Vapid> {
        let mut p = Plan::new(Mode::Read);
        p.add(
            "SELECT vapid_private,vapid_public FROM push_config WHERE singleton=1",
            vec![],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[0].rows.as_slice() else {
            return Err(Error::Database);
        };
        Ok(Vapid {
            private_key: text(&row[0])?,
            public_key: text(&row[1])?,
        })
    }
    pub fn vapid(&self) -> Result<String> {
        let mut p = Plan::new(Mode::Read);
        p.add(
            "SELECT vapid_public FROM push_config WHERE singleton=1",
            vec![],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[0].rows.as_slice() else {
            return Err(Error::Database);
        };
        text(&row[0])
    }

    pub fn subscribe(
        &self,
        token: Option<&str>,
        scope: &str,
        events: Option<Vec<String>>,
        endpoint: &str,
        keys: Keys,
        cap: Option<&str>,
        random: &mut impl Random,
    ) -> Result<SubscribeResult> {
        if !valid_scope(scope) || parse_endpoint(endpoint).is_none() || !valid_keys(&keys) {
            return Err(Error::Push("invalid_subscription"));
        }
        let bits = event_bits(events)?;
        let (id, new_cap) = identity(random)?;
        let params = vec![
            cell(endpoint),
            cell(scope),
            Cell::Integer(bits),
            optional(cap.map(|v| digest(v.as_bytes())).as_deref()),
            optional(token.map(|v| digest(v.as_bytes())).as_deref()),
            cell(&id),
            cell(digest(new_cap.as_bytes())),
            cell(keys.p256dh),
            cell(keys.auth),
        ];
        let matching = "s.endpoint=?1 AND s.scope=?2 AND s.events=?3";
        let exists = format!("EXISTS(SELECT 1 FROM subscriptions s WHERE {matching})");
        let mut p = Plan::new(Mode::Write);
        let old = p.add(
            &format!("SELECT id FROM subscriptions s WHERE {matching}"),
            params[..3].to_vec(),
        );
        p.require(
            &format!("SELECT 1 WHERE NOT {exists} OR ?4 IS NOT NULL"),
            params[..4].to_vec(),
            Error::Push("capability_required"),
        );
        p.require(&format!("SELECT 1 WHERE NOT {exists} OR EXISTS(SELECT 1 FROM subscriptions s WHERE {matching} AND s.cap_hash=?4)"),params[..4].to_vec(),Error::Push("invalid_capability"));
        p.require(&format!("SELECT 1 FROM push_config WHERE singleton=1 AND ({exists} OR (SELECT count(*) FROM subscriptions)<max_subscriptions)"),params[..3].to_vec(),Error::Push("subscriptions_full"));
        p.require(
            &format!("SELECT 1 WHERE {exists} OR ?5 IS NOT NULL"),
            params[..5].to_vec(),
            Error::Push("grant_user_token_required"),
        );
        p.require(&format!("SELECT 1 WHERE {exists} OR EXISTS(SELECT 1 FROM credentials WHERE kind='user' AND hash=?5)"),params[..5].to_vec(),D::InvalidUserToken);
        p.require(&format!("SELECT 1 WHERE {exists} OR EXISTS(SELECT 1 FROM credentials c JOIN grants g ON g.id=c.grant_id WHERE c.kind='user' AND c.hash=?5 AND g.operations&32<>0)"),params[..5].to_vec(),D::ForbiddenOperation);
        p.require(&format!("SELECT 1 WHERE {exists} OR EXISTS(SELECT 1 FROM credentials c JOIN grants g ON g.id=c.grant_id WHERE c.kind='user' AND c.hash=?5 AND {})",crate::authority::SCOPE_SUBSET),params[..5].to_vec(),D::OutsideScope);
        p.require(&format!("SELECT 1 WHERE {exists} OR NOT EXISTS(SELECT 1 FROM credentials c JOIN grant_ancestors a ON a.descendant=c.grant_id JOIN grants g ON g.id=a.ancestor JOIN grant_usage u ON u.id=g.id WHERE c.kind='user' AND c.hash=?5 AND (u.bytes+4096>g.max_bytes OR u.objects+1>g.max_objects))"),params[..5].to_vec(),D::QuotaExceeded);
        p.require(
            &format!(
                "SELECT 1 WHERE {exists} OR NOT EXISTS(SELECT 1 FROM subscriptions WHERE id=?6)"
            ),
            params[..6].to_vec(),
            D::RandomFailed,
        );
        p.add(
            &format!(
                "UPDATE subscriptions AS s SET cap_hash=?7,p256dh=?8,auth=?9 WHERE {matching}"
            ),
            params.clone(),
        );
        p.add(&format!("INSERT INTO subscriptions SELECT ?6,c.grant_id,?2,?3,?1,?8,?9,?7 FROM credentials c WHERE c.kind='user' AND c.hash=?5 AND NOT {exists}"),params.clone());
        let new = p.add(
            &format!("SELECT id FROM subscriptions s WHERE {matching}"),
            params[..3].to_vec(),
        );
        let r = p.run(&self.executor)?;
        let [row] = r[new].rows.as_slice() else {
            return Err(Error::Database);
        };
        Ok(SubscribeResult {
            id: text(&row[0])?,
            capability: new_cap,
            deduped: !r[old].rows.is_empty(),
        })
    }

    pub fn update_subscription(
        &self,
        id: &str,
        cap: &str,
        endpoint: Option<&str>,
        keys: Option<Keys>,
    ) -> Result<()> {
        let mut p = Plan::new(Mode::Write);
        require_capability(&mut p, id, cap);
        if endpoint.is_none() && keys.is_none() {
            p.require("SELECT 1 WHERE 0", vec![], Error::Push("nothing_to_update"));
        }
        if let Some(endpoint) = endpoint {
            if parse_endpoint(endpoint).is_none() {
                p.require(
                    "SELECT 1 WHERE 0",
                    vec![],
                    Error::Push("invalid_subscription"),
                );
            }
            p.require("SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM subscriptions old JOIN subscriptions other ON old.scope=other.scope AND old.events=other.events WHERE old.id=?1 AND other.id<>?1 AND other.endpoint=?2)",vec![cell(id),cell(endpoint)],Error::Push("endpoint_in_use"));
        }
        if keys.as_ref().is_some_and(|k| !valid_keys(k)) {
            p.require(
                "SELECT 1 WHERE 0",
                vec![],
                Error::Push("invalid_subscription"),
            );
        }
        p.change("UPDATE subscriptions SET endpoint=coalesce(?2,endpoint),p256dh=coalesce(?3,p256dh),auth=coalesce(?4,auth) WHERE id=?1",
            vec![cell(id),optional(endpoint),optional(keys.as_ref().map(|k|k.p256dh.as_str())),optional(keys.as_ref().map(|k|k.auth.as_str()))],Error::Database);
        p.run(&self.executor)?;
        Ok(())
    }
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
    /// Trusted local delivery result, applied conditionally to the same
    /// generation and subscription identity. No receipt JSON files.
    pub fn apply_receipt(&self, receipt: &Receipt) -> Result<bool> {
        if !receipt.valid() {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Read);
        p.add(
            &format!("{DELIVERY_SELECT} WHERE s.id=?1"),
            vec![cell(&receipt.id)],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[0].rows.as_slice() else {
            return Ok(false);
        };
        let current = delivery(row)?;
        if current.pending.generation != receipt.generation
            || record_hash(&current.subscription) != receipt.record_hash
        {
            return Ok(false);
        }
        let sub = current.subscription;
        let mut p = Plan::new(Mode::Write);
        p.require("SELECT 1 FROM subscriptions s JOIN outbox o ON o.subscription=s.id WHERE s.id=?1 AND o.generation=?2 AND s.endpoint=?3 AND s.p256dh=?4 AND s.auth=?5 AND s.cap_hash=?6",
            vec![cell(&receipt.id),Cell::Integer(i64::try_from(receipt.generation).map_err(|_|Error::Database)?),cell(sub.endpoint),cell(sub.keys.p256dh),cell(sub.keys.auth),cell(sub.cap_hash)],Error::Push("stale_receipt"));
        match receipt.outcome {
            Outcome::Ack => {
                p.change(
                    "DELETE FROM outbox WHERE subscription=?1",
                    vec![cell(&receipt.id)],
                    Error::Database,
                );
            }
            Outcome::Retire => {
                p.change(
                    "DELETE FROM subscriptions WHERE id=?1",
                    vec![cell(&receipt.id)],
                    Error::Database,
                );
            }
            Outcome::Retry => {
                p.change("UPDATE outbox SET attempts=?2,next_at=?3 WHERE subscription=?1 AND attempts<?2",
                vec![cell(&receipt.id),Cell::Integer(receipt.attempts as i64),Cell::Integer(i64::try_from(receipt.next_at).map_err(|_|Error::Database)?)],Error::Push("stale_receipt"));
            }
        }
        match p.run(&self.executor) {
            Ok(_) => Ok(true),
            Err(Error::Push("stale_receipt")) => Ok(false),
            Err(e) => Err(e),
        }
    }
}
