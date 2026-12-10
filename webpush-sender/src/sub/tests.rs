//! Synthetic address-policy regressions: no sockets and no real DNS.
use super::{Resolver, validate_url};
use crate::error::{Error, IoFailure};
use std::{collections::HashMap, net::IpAddr};

impl Resolver for HashMap<String, Vec<IpAddr>> {
    fn resolve(&self, h: &str) -> core::result::Result<Vec<IpAddr>, IoFailure> {
        self.get(h).cloned().ok_or(IoFailure)
    }
}
fn one(host: &str, ip: &str) -> HashMap<String, Vec<IpAddr>> {
    HashMap::from([(host.to_owned(), vec![ip.parse().unwrap()])])
}

#[test]
fn global_pins_and_iana_special_ranges() {
    for ip in ["93.184.216.34", "8.8.8.8", "2606:4700::1111"] {
        let t = validate_url("https://push.example/p", &one("push.example", ip)).unwrap();
        assert_eq!((t.ip.to_string(), t.port), (ip.to_owned(), 443));
    }
    for ip in ["64:ff9b::808:808", "192.0.0.9", "192.0.0.10"] {
        let t = validate_url("https://a/p", &one("a", ip)).unwrap();
        assert_eq!((t.ip.to_string(), t.port), (ip.to_owned(), 443));
    }
    for ip in [
        "192.0.0.1",
        "100::1",
        "3fff::1",
        "64:ff9b:1::1",
        "64:ff9b::0a00:1",
        "100:0:0:1::1",
        "5f00::1",
    ] {
        let r = validate_url("https://a/p", &one("a", ip));
        assert!(
            matches!(r, Err(Error::Transport("no-public-address"))),
            "{ip}"
        );
    }
}

mod endpoint_policy;
