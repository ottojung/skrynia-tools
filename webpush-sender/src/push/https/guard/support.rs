//! Shared synthetic request builders; no sockets or DNS.
use super::PushRequest;
use std::net::{IpAddr, Ipv4Addr};

pub fn request(host: &str, ip: IpAddr) -> PushRequest {
    PushRequest {
        host: host.into(),
        ip,
        port: 443,
        path: "/x".into(),
        authorization: "vapid t=t, k=k".into(),
        ttl: 60,
        topic: [0; 16],
        body: vec![1],
    }
}

pub fn global() -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))
}
