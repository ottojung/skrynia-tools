use super::*;
use skrynia_grant_push::{Keys, Registration};
use skrynia_grant_wire::SubscriptionKeys;

fn keys(k: SubscriptionKeys) -> Keys {
    Keys {
        p256dh: k.p256dh,
        auth: k.auth,
    }
}

pub(super) fn answer(db: &Metadata<Guest>, req: Request) -> Result<Value, Error> {
    match req {
        Request::Vapid => db.vapid().map(|v| json!({"publicKey":v})),
        Request::Subscribe(r) => {
            let request = Registration {
                token: r.token.as_deref(),
                capability: r.capability.as_deref(),
                locations: &r.locations,
                events: r.events,
                endpoint: &r.endpoint,
                keys: keys(r.keys),
            };
            value(db.subscribe(request, &mut Entropy)?)
        }
        Request::UpdateSubscription(r) => db
            .update_subscription(
                &r.id,
                &r.capability,
                r.endpoint.as_deref(),
                r.keys.map(keys),
            )
            .map(null),
        Request::Unsubscribe(r) => db.unsubscribe(&r.id, &r.capability).map(null),
        _ => Err(Error::Database),
    }
}
