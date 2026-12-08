//! Loopback-only kernel endpoint and public routing ID; no operator token is accepted here.
use super::config::Config;
use std::net::{IpAddr, Ipv4Addr};
use webpush_sender::p1::ProgramEndpoint;

pub fn build(cfg: &Config) -> ProgramEndpoint {
    ProgramEndpoint {
        ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        port: cfg.kernel_port,
        program_id: cfg.program_id,
        timeout_ms: 15_000,
        max_request_bytes: 2 * 1024 * 1024,
        max_response_bytes: 2 * 1024 * 1024,
    }
}
