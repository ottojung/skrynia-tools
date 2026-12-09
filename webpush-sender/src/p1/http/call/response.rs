use super::P1Failure;
use reqwest::{StatusCode, blocking::Response};
use std::io::Read;

pub(super) fn read(response: Response, max: usize) -> core::result::Result<Vec<u8>, P1Failure> {
    let bound = u64::try_from(max).map_err(|_| P1Failure::Io)?;
    if response.status() != StatusCode::OK {
        return Err(P1Failure::from_status(response.status().as_u16()));
    }
    if response.content_length().is_some_and(|n| n > bound) {
        return Err(P1Failure::Io);
    }
    let mut body = Vec::new();
    response
        .take(bound.saturating_add(1))
        .read_to_end(&mut body)
        .map_err(|_| P1Failure::Io)?;
    if body.is_empty() || body.len() > max {
        return Err(P1Failure::Io);
    }
    Ok(body)
}
