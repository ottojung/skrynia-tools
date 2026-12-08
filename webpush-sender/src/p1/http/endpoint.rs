//! Pinned loopback kernel endpoint and public program ID.
//! No DNS, no remote endpoint and no operator/P0 token are ever accepted here.
use super::{Error, Result};
use std::net::IpAddr;

pub const PATH: &str = "/";
const MAX_BODY: usize = 16 * 1024 * 1024;

pub struct ProgramEndpoint {
    pub ip: IpAddr,
    pub port: u16,
    pub program_id: [u8; 32],
    pub timeout_ms: u64,
    pub max_request_bytes: usize,
    pub max_response_bytes: usize,
}

impl ProgramEndpoint {
    pub fn validate(&self) -> Result<()> {
        if !self.ip.is_loopback() || self.port == 0 {
            return Err(Error::Ssrf("program-endpoint"));
        }
        let limits = [self.max_request_bytes, self.max_response_bytes];
        if self.timeout_ms == 0
            || self.timeout_ms > 60_000
            || limits.iter().any(|n| *n == 0 || *n > MAX_BODY)
        {
            return Err(Error::Config("program-bound"));
        }
        Ok(())
    }

    pub fn url(&self) -> String {
        let host = match self.ip {
            IpAddr::V4(v) => v.to_string(),
            IpAddr::V6(v) => format!("[{v}]"),
        };
        format!("http://{host}:{}{PATH}", self.port)
    }
}
