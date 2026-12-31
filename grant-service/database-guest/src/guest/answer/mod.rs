use super::host::Entropy;
use super::{Error, Guest, Metadata, Request, meta};
use serde_json::{Value, json};
use skrynia_grant_model::GrantSpec;

mod push;

fn value(v: impl serde::Serialize) -> Result<Value, Error> {
    serde_json::to_value(v).map_err(|_| Error::Database)
}

fn null(_: ()) -> Value {
    Value::Null
}

/// Every operation that neither reads nor stages object bytes.
pub(super) fn answer(db: &Metadata<Guest>, req: Request) -> Result<Value, Error> {
    match req {
        Request::Head(r) => db.head(&r.key).map(|v| meta(&v)),
        Request::Delete(r) => db
            .delete(&r.token, &r.key, r.if_sha256.as_deref())
            .map(null),
        Request::Delegate(r) => {
            let spec = GrantSpec {
                locations: r.locations,
                operations: r.operations,
                max_bytes: r.max_bytes,
                max_objects: r.max_objects,
            };
            value(db.delegate(&r.token, spec, &mut Entropy)?)
        }
        Request::List(r) => {
            let limit = r.limit.unwrap_or(1000);
            value(db.list(&r.token, &r.locations, limit, r.after.as_deref())?)
        }
        Request::Inspect(r) => value(db.inspect(&r.id, &r.token)?),
        Request::IssueToken(r) => value(db.issue(&r.id, &r.token, &mut Entropy)?),
        Request::RevokeToken(r) => db.revoke_user(&r.id, &r.token, &r.user_id).map(null),
        Request::RevokeGrant(r) => db.revoke_grant(&r.id, &r.token).map(null),
        Request::Publish(r) => db.publish(&r.token, &r.key, &r.if_sha256).map(null),
        Request::Unpublish(r) => db.unpublish(&r.token, &r.key).map(null),
        push => push::answer(db, push),
    }
}
