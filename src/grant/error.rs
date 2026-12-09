//! Definitive grant denials and the shared request roundtrip.
//! Transport failures and malformed replies are never denials.
use {super::Transport, super::frame, serde_json::Value};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GrantError {
    Unauthorized,
    Forbidden,
    NotFound,
    Exists,
    Mismatch,
    Quota,
    Page,
    Request,
    Internal,
}

impl GrantError {
    pub fn from_server(name: &str) -> Self {
        match name {
            "invalid_grant_user_token" | "invalid_grant_issuer_token" => Self::Unauthorized,
            "grant_operation_forbidden" | "location_not_authorized" => Self::Forbidden,
            "object_not_found" | "grant_not_found" | "user_not_found" => Self::NotFound,
            "object_exists" | "path_conflict" => Self::Exists,
            "content_mismatch" => Self::Mismatch,
            "grant_quota_exceeded" => Self::Quota,
            "invalid_page" => Self::Page,
            "invalid_key" | "invalid_locations" | "invalid_operations" => Self::Request,
            "invalid_grant_limits" | "invalid_precondition" | "invalid_request" => Self::Request,
            _ => Self::Internal,
        }
    }
}

pub enum Failure {
    Denied(GrantError, String),
    Unknown(String),
}

type Built = anyhow::Result<(Value, Vec<u8>)>;
type Reply = Result<(Value, Vec<u8>), Failure>;

pub fn send(t: &dyn Transport, endpoint: &str, program: &str, built: Built) -> Reply {
    let (header, payload) = built.map_err(|e| Failure::Unknown(format!("bad input: {e}")))?;
    let raw = frame::encode(&header, &payload).map_err(|e| Failure::Unknown(e.to_string()))?;
    let reply = t.post(endpoint, program, &raw).map_err(Failure::Unknown)?;
    let (head, data) =
        frame::decode_response(&reply).map_err(|e| Failure::Unknown(e.to_string()))?;
    if head.get("ok") == Some(&Value::Bool(true)) {
        return Ok((head.get("result").cloned().unwrap_or(Value::Null), data));
    }
    if !data.is_empty() {
        return Err(Failure::Unknown("error frame carries data".into()));
    }
    let name = head.get("error").and_then(Value::as_str).unwrap_or("");
    Err(Failure::Denied(GrantError::from_server(name), name.into()))
}
