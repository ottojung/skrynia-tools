//! One static file through ordinary head/create/modify with ack verification.
use serde_json::Value;
use skrynia_tools::grant::{Failure, Transport, UserToken, create, head, modify, send};

pub type StepError = (i32, String);

fn failed(e: Failure) -> StepError {
    match e {
        Failure::Denied(_, name) => (1, format!("denied: {name}")),
        Failure::Unknown(what) => (2, format!("unknown outcome: {what}")),
    }
}

fn sha(result: &Value) -> Option<&str> {
    result.get("sha256").and_then(Value::as_str)
}

pub fn install_one(
    t: &dyn Transport,
    endpoint: &str,
    program: &str,
    token: &UserToken,
    key: &str,
    bytes: &[u8],
    local: &str,
) -> Result<&'static str, StepError> {
    let existing = match send(t, endpoint, program, head(key)) {
        Ok((result, data)) => {
            if !data.is_empty() {
                return Err((2, "unexpected head body".into()));
            }
            match sha(&result) {
                Some(value) => Some(value.to_string()),
                None => return Err((2, "head missing digest".into())),
            }
        }
        Err(Failure::Denied(_, name)) if name == "object_not_found" => None,
        Err(e) => return Err(failed(e)),
    };
    if existing.as_deref() == Some(local) {
        return Ok("unchanged");
    }
    let (built, status) = match existing {
        None => (create(token, key, bytes), "created"),
        Some(old) => (modify(token, key, Some(&old), bytes), "updated"),
    };
    let (result, data) = send(t, endpoint, program, built).map_err(failed)?;
    if !data.is_empty() {
        return Err((2, "unexpected mutation body".into()));
    }
    if sha(&result) != Some(local) {
        return Err((2, "acknowledged digest mismatch".into()));
    }
    Ok(status)
}
