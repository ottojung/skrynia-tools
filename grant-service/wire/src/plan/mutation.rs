use super::{Body, Change, Error, Plan, Random, Request, Result, State, metadata, reply, val};

pub(super) fn mutation(
    state: &State,
    req: Request,
    body: Body<'_>,
    random: &mut impl Random,
) -> Result<Plan> {
    let mut candidate = state.clone();
    let (result, change) = match (req, body) {
        (Request::Create(r), Body::Bytes(bytes)) => {
            let meta = candidate.create(&r.token, &r.key, bytes)?;
            (val(meta)?, put(r.key, bytes))
        }
        (Request::Create(r), Body::Staged { staged, meta }) => {
            let meta = candidate.create_meta(&r.token, &r.key, meta)?;
            (val(meta)?, Change::PutStaged { key: r.key, staged })
        }
        (Request::Modify(r), Body::Bytes(bytes)) => {
            let meta = candidate.modify(&r.token, &r.key, r.if_sha256.as_deref(), bytes)?;
            (val(meta)?, put(r.key, bytes))
        }
        (Request::Modify(r), Body::Staged { staged, meta }) => {
            let meta = candidate.modify_meta(&r.token, &r.key, r.if_sha256.as_deref(), meta)?;
            (val(meta)?, Change::PutStaged { key: r.key, staged })
        }
        (req, Body::Bytes([])) => metadata::mutation(&mut candidate, req, random)?,
        _ => return Err(Error::InvalidState),
    };
    Ok(reply(result, &[], Some((candidate, change))))
}

fn put(key: String, bytes: &[u8]) -> Change {
    Change::Put {
        key,
        bytes: bytes.to_vec(),
    }
}
