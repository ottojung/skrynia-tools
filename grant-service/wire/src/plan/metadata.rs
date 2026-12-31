use super::{Change, Error, Random, Request, Result, State, val};
use serde_json::Value;
use skrynia_grant_model::GrantSpec;

pub(super) fn mutation(
    candidate: &mut State,
    req: Request,
    random: &mut impl Random,
) -> Result<(Value, Change)> {
    match req {
        Request::Delete(r) => {
            candidate.delete(&r.token, &r.key, r.if_sha256.as_deref())?;
            Ok((Value::Null, Change::Delete { key: r.key }))
        }
        Request::Delegate(r) => {
            let spec = GrantSpec {
                locations: r.locations,
                operations: r.operations,
                max_bytes: r.max_bytes,
                max_objects: r.max_objects,
            };
            let issued = candidate.create_grant(&r.token, spec, random)?;
            Ok((val(issued)?, Change::Metadata))
        }
        Request::IssueToken(r) => {
            let issued = candidate.issue_credential(&r.id, &r.token, random)?;
            Ok((val(issued)?, Change::Metadata))
        }
        Request::RevokeToken(r) => {
            candidate.revoke_credential(&r.id, &r.token, &r.user_id)?;
            Ok((Value::Null, Change::Metadata))
        }
        Request::RevokeGrant(r) => {
            let removed_subscriptions = candidate.revoke_grant(&r.id, &r.token)?;
            let change = Change::Revoke {
                removed_subscriptions,
            };
            Ok((Value::Null, change))
        }
        _ => Err(Error::InvalidState),
    }
}
