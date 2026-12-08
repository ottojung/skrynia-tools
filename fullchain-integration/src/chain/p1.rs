//! HttpP1 transport bound to the real kernel and public service ID.
use std::net::IpAddr;
use webpush_sender::p1::{HttpP1, ProgramEndpoint};

pub fn transport(kernel: &super::Kernel) -> HttpP1 {
    let cfg = ProgramEndpoint {
        ip: IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
        port: kernel.port,
        program_id: kernel.program_id,
        timeout_ms: 10_000,
        max_request_bytes: 512 * 1024,
        max_response_bytes: 512 * 1024,
    };
    HttpP1::new(cfg).expect("program endpoint")
}
