//! One request whose body may be a file, sent with exact framing.
mod body;
mod prefix;
use self::body::open;
use self::prefix::Prefix;
use super::receive::receive;
use super::{BodySource, Failure, frame::MAX_FRAME};
use serde_json::Value;

pub fn send(
    endpoint: &str,
    program: &str,
    header: &Value,
    body: BodySource,
    out: Option<&str>,
) -> Result<Value, Failure> {
    let unknown = |what: &str| Failure::Unknown(what.to_string());
    let raw = serde_json::to_vec(header).map_err(|e| unknown(&e.to_string()))?;
    if raw.len() > MAX_FRAME - 4 {
        return Err(unknown("request exceeds frame limit"));
    }
    let id = hex::decode(program).map_err(|_| unknown("invalid program ID"))?;
    if id.len() != 32 {
        return Err(unknown("invalid program ID"));
    }
    let mut prefix = id;
    prefix.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    prefix.extend_from_slice(&raw);
    let (body, size) = open(body)?;
    let total = prefix.len() as u64 + size;
    let reader = Prefix {
        head: std::io::Cursor::new(prefix),
        body,
    };
    let client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| unknown(&e.to_string()))?;
    let response = client
        .post(endpoint)
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .body(reqwest::blocking::Body::sized(reader, total))
        .send()
        .map_err(|_| unknown("transport failed"))?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(unknown(&format!(
            "unexpected HTTP status {}",
            response.status()
        )));
    }
    receive(response, out)
}
