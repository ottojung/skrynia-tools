use super::{Body, Error, Plan, Random, Request, Result, State, fail, failure, mutation};
use super::{reply, val};
use skrynia_grant_model::digest;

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
    let result = match req {
        Request::Get(r) => object(state, &r.key, read),
        Request::Head(r) => state.get(&r.key).and_then(answer),
        Request::List(r) => state
            .list(
                &r.token,
                &r.locations,
                r.limit.unwrap_or(1000),
                r.after.as_deref(),
            )
            .and_then(answer),
        Request::Inspect(r) => state.inspect(&r.id, &r.token).and_then(answer),
        other => mutation::mutation(state, other, body, random),
    };
    Some(result.unwrap_or_else(|e| fail(failure::error_name(e))))
}

fn answer(value: impl serde::Serialize) -> Result<Plan> {
    Ok(reply(val(value)?, &[], None))
}

fn object(
    state: &State,
    key: &str,
    read: impl FnOnce(&str) -> Result<Option<Vec<u8>>>,
) -> Result<Plan> {
    let meta = state.get(key)?;
    let data = read(key)?.ok_or(Error::InvalidState)?;
    if data.len() as u64 != meta.bytes || digest(&data) != meta.sha256 {
        return Err(Error::InvalidState);
    }
    Ok(reply(val(meta)?, &data, None))
}
