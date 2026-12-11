//! The generic outbound push request, independent of any service namespace.

use std::net::IpAddr;

#[derive(Clone)]
pub struct PushRequest {
    pub host: String,
    pub ip: IpAddr,
    pub port: u16,
    pub path: String,
    pub authorization: String,
    pub ttl: u32,
    pub topic: [u8; 16],
    pub body: Vec<u8>,
}
