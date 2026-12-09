//! Buffered request transport; replies stay within one frame.
use super::Transport;
use super::frame;
use anyhow::Result;
use std::io::Read;

pub struct RealTransport(reqwest::blocking::Client);

impl RealTransport {
    pub fn new() -> Result<Self> {
        let http = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(60));
        Ok(Self(
            http.redirect(reqwest::redirect::Policy::none()).build()?,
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
}
