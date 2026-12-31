use super::*;

impl<E: Executor> Metadata<E> {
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
            p.reject(Error::Push("nothing_to_update"));
        }
        if let Some(endpoint) = endpoint {
            if parse_endpoint(endpoint).is_none() {
                p.reject(Error::Push("invalid_subscription"));
            }
            p.require("SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM subscriptions old JOIN subscriptions other ON old.scope=other.scope AND old.events=other.events WHERE old.id=?1 AND other.id<>?1 AND other.endpoint=?2)",vec![cell(id),cell(endpoint)],Error::Push("endpoint_in_use"));
        }
        if keys.as_ref().is_some_and(|k| !valid_keys(k)) {
            p.reject(Error::Push("invalid_subscription"));
        }
        p.change("UPDATE subscriptions SET endpoint=coalesce(?2,endpoint),p256dh=coalesce(?3,p256dh),auth=coalesce(?4,auth) WHERE id=?1",
            vec![cell(id),optional(endpoint),optional(keys.as_ref().map(|k|k.p256dh.as_str())),optional(keys.as_ref().map(|k|k.auth.as_str()))],Error::Database);
        p.run(&self.executor)?;
        Ok(())
    }
}
