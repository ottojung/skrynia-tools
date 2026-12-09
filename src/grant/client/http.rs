//! Buffered request transport; replies stay within one frame.
use super::Transport;
use super::frame;
use anyhow::Result;
use std::io::Read;

pub struct RealTransport(reqwest::blocking::Client, Option<std::time::Duration>);

impl RealTransport {
    pub fn new(timeout: Option<std::time::Duration>) -> Result<Self> {
        let limit = timeout.unwrap_or(std::time::Duration::from_secs(60));
        let http = reqwest::blocking::Client::builder().timeout(limit);
        Ok(Self(
            http.redirect(reqwest::redirect::Policy::none()).build()?,
            timeout,
        ))
    }
}

impl Transport for RealTransport {
    fn post(&self, endpoint: &str, program: &str, payload: &[u8]) -> Result<Vec<u8>, String> {
        let framed = frame::request(program, payload).map_err(|e| e.to_string())?;
        let unknown = || "transport failed; outcome unknown".to_string();
        let response = self
            .0
            .post(endpoint)
            .body(framed)
            .send()
            .map_err(|_| unknown())?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(format!(
                "unexpected HTTP status {}; outcome unknown",
                response.status()
            ));
        }
        let mut bytes = Vec::new();
        response
            .take((frame::MAX_FRAME + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| unknown())?;
        if bytes.len() > frame::MAX_FRAME {
            return Err(unknown());
        }
        Ok(bytes)
    }
    fn timeout(&self) -> Option<std::time::Duration> {
        self.1
    }
}
