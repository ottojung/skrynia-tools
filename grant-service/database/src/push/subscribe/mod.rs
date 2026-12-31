use super::events::event_bits;
use super::*;

mod checks;

const MATCHING: &str = "s.endpoint=?1 AND s.scope=?2 AND s.events=?3";
impl<E: Executor> Metadata<E> {
    pub fn subscribe(
        &self,
        request: Registration<'_>,
        random: &mut impl Random,
    ) -> Result<SubscribeResult> {
        if !valid_scope(request.locations)
            || parse_endpoint(request.endpoint).is_none()
            || !valid_keys(&request.keys)
        {
            return Err(Error::Push("invalid_subscription"));
        }
        let secret = |v: Option<&str>| optional(v.map(|v| digest(v.as_bytes())).as_deref());
        let bits = event_bits(request.events)?;
        let (id, capability) = identity(random)?;
        let params = vec![
            cell(request.endpoint),
            cell(request.locations),
            Cell::Integer(bits),
            secret(request.capability),
            secret(request.token),
            cell(&id),
            cell(digest(capability.as_bytes())),
            cell(request.keys.p256dh),
            cell(request.keys.auth),
        ];
        let select = format!("SELECT id FROM subscriptions s WHERE {MATCHING}");
        let mut p = Plan::new(Mode::Write);
        let old = p.add(&select, params[..3].to_vec());
        checks::require(&mut p, &params);
        checks::store(&mut p, &params);
        let new = p.add(&select, params[..3].to_vec());
        let r = p.run(&self.executor)?;
        Ok(SubscribeResult {
            id: text(&one(&r[new])?[0])?,
            capability,
            deduped: !r[old].rows.is_empty(),
        })
    }
}
