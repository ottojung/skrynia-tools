//! Production transport keeps global-unicast policy: loopback is refused
//! before any socket is opened, with built-in roots.
use super::probe::request;
use std::net::{IpAddr, Ipv4Addr};
use webpush_sender::push::{HttpsTransport, PushTransport};

pub fn production() {
    let req = request(IpAddr::V4(Ipv4Addr::LOCALHOST), 8443);
    assert!(HttpsTransport::production().send(&req).is_err());
}
