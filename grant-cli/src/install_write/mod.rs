//! One static file through ordinary head/create/modify with ack verification.
mod head;
use head::{current, sha};
use skrynia_tools::grant::{BodySource, Failure, Transport, UserToken, create, modify};
use std::path::Path;

pub type StepError = (i32, String);

pub(super) fn failed(e: Failure) -> StepError {
    match e {
        Failure::Denied(_, name) => (1, format!("denied: {name}")),
        Failure::Unknown(what) => (2, format!("unknown outcome: {what}")),
    }
}

pub fn install_one(
    t: &dyn Transport,
    endpoint: &str,
    program: &str,
    token: &UserToken,
    key: &str,
    path: &Path,
    local: &str,
) -> Result<&'static str, StepError> {
    let existing = current(t, endpoint, program, key)?;
    if existing.as_deref() == Some(local) {
        return Ok("unchanged");
    }
    let (header, status) = match existing {
        None => create(token, key, &[]).map(|(h, _)| (h, "created")),
        Some(old) => modify(token, key, Some(&old), &[]).map(|(h, _)| (h, "updated")),
    }
    .map_err(|e| (3, format!("invalid input: {e}")))?;
    let result = t
        .send_stream(
            endpoint,
            program,
            &header,
            BodySource::File(path.to_path_buf()),
            None,
        )
        .map_err(failed)?;
    if sha(&result) != Some(local) {
        return Err((2, "acknowledged digest mismatch".into()));
    }
    Ok(status)
}
