//! Definitive grant denials and the shared request roundtrip.
//! Transport failures and malformed replies are never denials.
use {super::Transport, super::frame, serde_json::Value};

mod code;
pub use code::GrantError;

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
    let op = header["op"].as_str().unwrap_or("");
    match head.get("ok") {
        Some(Value::Bool(true))
            if !head["result"].is_null() && matches!(op, "publish" | "unpublish") =>
        {
            Err(Failure::Unknown(
                "unexpected publication acknowledgement".into(),
            ))
        }
        Some(Value::Bool(true)) if op == "get" || data.is_empty() => {
            Ok((head["result"].clone(), data))
        }
        Some(Value::Bool(true)) => Err(Failure::Unknown("unexpected trailing bytes".into())),
        _ if !data.is_empty() => Err(Failure::Unknown("error frame carries data".into())),
        _ => {
            let name = head.get("error").and_then(Value::as_str).unwrap_or("");
            Err(Failure::Denied(GrantError::from_server(name), name.into()))
        }
    }
}
