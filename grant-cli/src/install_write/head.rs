//! Public digest probe before a static file write.
use super::StepError;
use skrynia_tools::grant::{Failure, Transport, head, send};

pub fn sha(result: &serde_json::Value) -> Option<&str> {
    result.get("sha256").and_then(serde_json::Value::as_str)
}

pub fn current(
    t: &dyn Transport,
    endpoint: &str,
    program: &str,
    key: &str,
) -> Result<Option<String>, StepError> {
    match send(t, endpoint, program, head(key)) {
        Ok((result, data)) => {
            if !data.is_empty() {
                return Err((2, "unexpected head body".into()));
            }
            match sha(&result) {
                Some(value) => Ok(Some(value.to_string())),
                None => Err((2, "head missing digest".into())),
            }
        }
        Err(Failure::Denied(_, name)) if name == "object_not_found" => Ok(None),
        Err(e) => Err(super::failed(e)),
    }
}
