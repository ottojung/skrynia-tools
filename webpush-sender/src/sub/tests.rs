//! Synthetic address-policy regressions: no sockets and no real DNS.
use super::{Resolver, validate_url};
use crate::error::{Error, IoFailure};
use std::{collections::HashMap, net::IpAddr};

struct Fixed(HashMap<String, Vec<IpAddr>>);
impl Resolver for Fixed {
    fn resolve(&self, h: &str) -> core::result::Result<Vec<IpAddr>, IoFailure> {
        self.0.get(h).cloned().ok_or(IoFailure)
    }
}
fn one(host: &str, ip: &str) -> Fixed {
    Fixed(HashMap::from([(
        host.to_owned(),
        vec![ip.parse().unwrap()],
    )]))
}

#[test]
fn global_v4_v6_and_dns_still_pin() {
    for ip in ["93.184.216.34", "8.8.8.8", "2606:4700::1111", "64:ff9b::1"] {
        let t = validate_url("https://push.example/p", &one("push.example", ip)).unwrap();
        assert_eq!((t.ip.to_string(), t.port), (ip.to_owned(), 443));
    }
}

#[test]
fn iana_special_ranges_are_denied() {
    for ip in [
        "192.0.0.1",
        "100::1",
        "3fff::1",
        "64:ff9b:1::1",
        "64:ff9b:2::1",
        "5f00::1",
    ] {
        let r = validate_url("https://push.example/p", &one("push.example", ip));
        assert!(matches!(r, Err(Error::Ssrf(_))), "{ip}");
    }
    let r = validate_url("https://a/p", &one("a", "100:0:0:1::1"));
    assert!(matches!(r, Err(Error::Ssrf(_))));
}

#[test]
fn url_ipv4_aliases_never_past_guard() {
    for alias in ["2130706433", "127.1", "0x7f000001", "0x7f.1"] {
        let r = validate_url(&format!("https://{alias}/p"), &one(alias, "93.184.216.34"));
        assert!(matches!(r, Err(Error::Ssrf(_))), "{alias}");
    }
}

#[test]
fn uppercase_authority_is_canonicalized() {
    let t = validate_url(
        "https://PUSH.EXAMPLE/p",
        &one("push.example", "93.184.216.34"),
    )
    .unwrap();
    assert_eq!(t.host, "push.example");
}
