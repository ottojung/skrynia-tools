//! Definitive grant denials and the shared request roundtrip.
//! Transport failures and malformed replies are never denials.
use {super::Transport, super::frame, serde_json::Value};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GrantError {
    Unauthorized,
    Forbidden,
    NotFound,
    Exists,
    Quota,
    Request,
    Internal,
}

impl GrantError {
    pub fn from_server(name: &str) -> Self {
        match name {
            "invalid_grant_user_token" | "invalid_grant_issuer_token" => Self::Unauthorized,
            "grant_operation_forbidden" | "location_not_authorized" => Self::Forbidden,
            "object_not_found" | "grant_not_found" | "user_not_found" => Self::NotFound,
            "object_exists" | "path_conflict" | "content_mismatch" => Self::Exists,
            "grant_quota_exceeded" => Self::Quota,
            _ if name.starts_with("invalid_") => Self::Request,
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
    let plain = header.get("op").and_then(Value::as_str) == Some("get") || data.is_empty();
    match head.get("ok") {
        Some(Value::Bool(true)) if plain => Ok((head["result"].clone(), data)),
        Some(Value::Bool(true)) => Err(Failure::Unknown("unexpected trailing bytes".into())),
        _ if !data.is_empty() => Err(Failure::Unknown("error frame carries data".into())),
        _ => {
            let name = head.get("error").and_then(Value::as_str).unwrap_or("");
            Err(Failure::Denied(GrantError::from_server(name), name.into()))
        }
    }
}
