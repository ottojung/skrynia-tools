use crate::{Request, error_frame, success_frame};
use serde_json::Value;
use skrynia_grant_model::{Error, GrantSpec, ObjectMeta, Random, Result, State, digest};

/// Object bytes are either already in memory (tests, small callers) or a
/// private staged file that the durable adapter must publish atomically.
pub enum Body<'a> {
    Bytes(&'a [u8]),
    Staged { staged: String, meta: ObjectMeta },
}

/// An object mutation and the corresponding private metadata candidate.
/// The adapter must commit them as one recoverable transaction before
/// returning the acknowledgment. Grant revocation includes push cleanup.
pub enum Change {
    Metadata,
    Put { key: String, bytes: Vec<u8> },
    PutStaged { key: String, staged: String },
    Delete { key: String },
    Revoke { removed_subscriptions: Vec<String> },
}
pub struct Plan {
    pub reply: Vec<u8>,
    pub mutation: Option<(State, Change)>,
}

fn error_name(e: Error) -> &'static str {
    match e {
        Error::InvalidKey => "invalid_key",
        Error::InvalidLocations => "invalid_locations",
        Error::InvalidOperations => "invalid_operations",
        Error::InvalidLimits => "invalid_grant_limits",
        Error::InvalidPrecondition => "invalid_precondition",
        Error::InvalidUserToken => "invalid_grant_user_token",
        Error::InvalidIssuerToken => "invalid_grant_issuer_token",
        Error::ForbiddenOperation => "grant_operation_forbidden",
        Error::OutsideScope => "location_not_authorized",
        Error::GrantMissing => "grant_not_found",
        Error::CredentialMissing => "user_not_found",
        Error::ObjectMissing => "object_not_found",
        Error::ObjectExists => "object_exists",
        Error::PathConflict => "path_conflict",
        Error::ContentMismatch => "content_mismatch",
        Error::QuotaExceeded => "grant_quota_exceeded",
        Error::InvalidPage => "invalid_page",
        Error::InvalidState | Error::RandomFailed => "internal",
    }
}
pub fn error_frame_for(e: Error) -> Vec<u8> {
    error_frame(error_name(e))
}

fn fail(name: &str) -> Plan {
    Plan {
        reply: error_frame(name),
        mutation: None,
    }
}
fn reply(value: Value, body: &[u8], mutation: Option<(State, Change)>) -> Plan {
    match success_frame(value, body) {
        Ok(reply) => Plan { reply, mutation },
        Err(_) => fail("internal"),
    }
}
fn val(v: impl serde::Serialize) -> Result<Value> {
    serde_json::to_value(v).map_err(|_| Error::InvalidState)
}

/// Read only authoritative bytes. The caller must hold its common
/// transaction/lease for the state read, planning and durable commit.
/// Push commands are returned to the shared push handler (None); this
/// planner does not claim to implement notification delivery.
pub fn plan(
    state: &State,
    req: Request,
    body: &[u8],
    random: &mut impl Random,
    read: impl FnOnce(&str) -> Result<Option<Vec<u8>>>,
) -> Option<Plan> {
    plan_body(state, req, Body::Bytes(body), random, read)
}

pub fn plan_body(
    state: &State,
    req: Request,
    body: Body<'_>,
    random: &mut impl Random,
    read: impl FnOnce(&str) -> Result<Option<Vec<u8>>>,
) -> Option<Plan> {
    if req.is_push() {
        return None;
    }
    let empty = matches!(&body, Body::Bytes(bytes) if bytes.is_empty());
    if !empty && !req.has_object_body() {
        return Some(fail("invalid_request"));
    }
    if matches!(
        req,
        Request::Get { .. } | Request::Head { .. } | Request::List { .. } | Request::Inspect { .. }
    ) && !empty
    {
        return Some(fail("invalid_request"));
    }
    let result = (|| -> Result<Plan> {
        match req {
            Request::Get { key } => {
                let meta = state.get(&key)?;
                let data = read(&key)?.ok_or(Error::InvalidState)?;
                if data.len() as u64 != meta.bytes || digest(&data) != meta.sha256 {
                    return Err(Error::InvalidState);
                }
                Ok(reply(val(meta)?, &data, None))
            }
            Request::Head { key } => Ok(reply(val(state.get(&key)?)?, &[], None)),
            Request::List {
                token,
                locations,
                limit,
                after,
            } => Ok(reply(
                val(state.list(&token, &locations, limit.unwrap_or(1000), after.as_deref())?)?,
                &[],
                None,
            )),
            Request::Inspect { token, id } => {
                Ok(reply(val(state.inspect(&id, &token)?)?, &[], None))
            }
            other => mutation(state, other, body, random),
        }
    })();
    Some(result.unwrap_or_else(|e| fail(error_name(e))))
}

fn mutation(state: &State, req: Request, body: Body<'_>, random: &mut impl Random) -> Result<Plan> {
    let mut candidate = state.clone();
    let (result, change) = match (req, body) {
        (Request::Create { token, key }, Body::Bytes(bytes)) => {
            let meta = candidate.create(&token, &key, bytes)?;
            (
                val(meta)?,
                Change::Put {
                    key,
                    bytes: bytes.to_vec(),
                },
            )
        }
        (Request::Create { token, key }, Body::Staged { staged, meta }) => {
            let meta = candidate.create_meta(&token, &key, meta)?;
            (val(meta)?, Change::PutStaged { key, staged })
        }
        (
            Request::Modify {
                token,
                key,
                if_sha256,
            },
            Body::Bytes(bytes),
        ) => {
            let meta = candidate.modify(&token, &key, if_sha256.as_deref(), bytes)?;
            (
                val(meta)?,
                Change::Put {
                    key,
                    bytes: bytes.to_vec(),
                },
            )
        }
        (
            Request::Modify {
                token,
                key,
                if_sha256,
            },
            Body::Staged { staged, meta },
        ) => {
            let meta = candidate.modify_meta(&token, &key, if_sha256.as_deref(), meta)?;
            (val(meta)?, Change::PutStaged { key, staged })
        }
        (req, Body::Bytes([])) => mutation_meta(&mut candidate, req, random)?,
        _ => return Err(Error::InvalidState),
    };
    Ok(reply(result, &[], Some((candidate, change))))
}

fn mutation_meta(
    candidate: &mut State,
    req: Request,
    random: &mut impl Random,
) -> Result<(Value, Change)> {
    match req {
        Request::Delete {
            token,
            key,
            if_sha256,
        } => {
            candidate.delete(&token, &key, if_sha256.as_deref())?;
            Ok((Value::Null, Change::Delete { key }))
        }
        Request::Delegate {
            token,
            locations,
            operations,
            max_bytes,
            max_objects,
        } => {
            let issued = candidate.create_grant(
                &token,
                GrantSpec {
                    locations,
                    operations,
                    max_bytes,
                    max_objects,
                },
                random,
            )?;
            Ok((val(issued)?, Change::Metadata))
        }
        Request::IssueToken { token, id } => Ok((
            val(candidate.issue_credential(&id, &token, random)?)?,
            Change::Metadata,
        )),
        Request::RevokeToken { token, id, user_id } => {
            candidate.revoke_credential(&id, &token, &user_id)?;
            Ok((Value::Null, Change::Metadata))
        }
        Request::RevokeGrant { token, id } => {
            let removed_subscriptions = candidate.revoke_grant(&id, &token)?;
            Ok((
                Value::Null,
                Change::Revoke {
                    removed_subscriptions,
                },
            ))
        }
        _ => Err(Error::InvalidState),
    }
}
