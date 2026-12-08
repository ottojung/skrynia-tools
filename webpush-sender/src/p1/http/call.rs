//! Single bounded binary POST to the pinned generic kernel.
//! No redirects, no proxies, no cookies, hard deadlines, fail-closed statuses.
use super::{Error, P1Failure, ProgramEndpoint, Result};
use reqwest::blocking::{Client, Response};
use reqwest::{StatusCode, redirect};
use std::io::Read;
use std::time::Duration;

pub fn client(edge: &ProgramEndpoint) -> Result<Client> {
    Client::builder()
        .no_proxy()
        .redirect(redirect::Policy::none())
        // No `cookies` feature: reqwest cannot retain ambient cookie state.
        .http1_only()
        .connect_timeout(Duration::from_millis(edge.timeout_ms))
        .timeout(Duration::from_millis(edge.timeout_ms))
        .build()
        .map_err(|_| Error::Transport("program-client"))
}

pub fn post(
    client: &Client,
    edge: &ProgramEndpoint,
    req: &[u8],
) -> core::result::Result<Vec<u8>, P1Failure> {
    if req.is_empty() || req.len() > edge.max_request_bytes.saturating_sub(32) {
        return Err(P1Failure::Io);
    }
    let mut body = Vec::with_capacity(32 + req.len());
    body.extend_from_slice(&edge.program_id);
    body.extend_from_slice(req);
    let response = client
        .post(edge.url())
        .header("Content-Type", "application/octet-stream")
        .body(body)
        .send()
        .map_err(|_| P1Failure::Io)?;
    read(response, edge.max_response_bytes)
}

fn read(response: Response, max: usize) -> core::result::Result<Vec<u8>, P1Failure> {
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
