//! The pinned address, not any ambient resolver, decides the TCP destination.
use super::ReplyPlan;
use super::probe::{request, seen, send, service};
use std::net::{IpAddr, Ipv4Addr};

pub fn pinned() {
    let svc = service(ReplyPlan::status(201));
    let req = request(svc.addr.ip(), 443);
    assert_eq!(send(&svc, &req, 2_000).unwrap().status, 201);
    let explicit = service(ReplyPlan::status(201));
    let req = request(explicit.addr.ip(), explicit.addr.port());
    assert_eq!(send(&explicit, &req, 2_000).unwrap().status, 201);
    let calls = seen(&explicit);
    assert_eq!(
        calls[0].host,
        format!("{}:{}", super::HOST, explicit.addr.port())
    );
    assert_eq!(calls[0].sni.as_deref(), Some(super::HOST));
    let mut wrong = request(svc.addr.ip(), 443);
    wrong.ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2));
    assert!(send(&svc, &wrong, 500).is_err());
}
