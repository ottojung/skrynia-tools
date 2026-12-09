//! One request whose body may be a file, sent with exact framing.
mod body;
mod hash;
mod prefix;
use self::body::stage;
use self::hash::finish;
use super::receive::{receive, verify_upload};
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
    let (reader, total, progress) = stage(body, id, &raw)?;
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
    let result = receive(response, out)?;
    if out.is_none()
        && let Some(shared) = progress
    {
        let (count, digest) = finish(&shared);
        verify_upload(&result, count, &digest)?;
    }
    Ok(result)
}
