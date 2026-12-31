use super::*;

fn matching_scopes(key: &str) -> Vec<Cell> {
    let mut scopes = vec![cell("*"), cell(key)];
    for i in 1..=key.len() {
        scopes.push(cell(format!("{}*", &key[..i])));
    }
    scopes
}

pub(super) fn enqueue(p: &mut Plan, key: &str, event: i64) {
    // Index exact and prefix subscription scopes rather than scanning all
    // subscriptions. Pending generations coalesce; existing backoff stays.
    let mut params = vec![Cell::Integer(event)];
    params.extend(matching_scopes(key));
    let slots = (2..=params.len())
        .map(|n| format!("?{n}"))
        .collect::<Vec<_>>()
        .join(",");
    let matches = format!("s.events&?1<>0 AND s.scope IN ({slots})");
    p.require(
        &format!(
            "SELECT 1 FROM push_config WHERE singleton=1
        AND (SELECT count(*) FROM outbox)+(SELECT count(*) FROM subscriptions s
        WHERE {matches} AND NOT EXISTS(SELECT 1 FROM outbox WHERE subscription=s.id))<=max_outbox"
        ),
        params.clone(),
        Error::OutboxFull,
    );
    p.add(
        &format!(
            "UPDATE push_config SET generation=generation+1 WHERE singleton=1
        AND EXISTS(SELECT 1 FROM subscriptions s WHERE {matches})"
        ),
        params.clone(),
    );
    p.add(
        &format!(
            "INSERT INTO outbox(subscription,generation,attempts,next_at)
        SELECT s.id,(SELECT generation FROM push_config WHERE singleton=1),0,0
        FROM subscriptions s WHERE {matches}
        ON CONFLICT(subscription) DO UPDATE SET generation=excluded.generation"
        ),
        params,
    );
}
