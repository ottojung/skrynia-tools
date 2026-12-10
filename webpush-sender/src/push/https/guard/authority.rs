//! Direct guard boundary: canonical authority and pinned IP.
use super::support::{global, request};
use super::{IpPolicy, valid};
use std::net::{IpAddr, Ipv4Addr};

#[test]
fn non_global_pinned_ip_rejected_at_guard() {
    let local = request("push.example.test", IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert!(!valid(&local, IpPolicy::GlobalOnly));
    #[cfg(feature = "test-transport")]
    assert!(valid(&local, IpPolicy::Fixture(8443)));
    assert!(valid(
        &request("push.example.test", global()),
        IpPolicy::GlobalOnly
    ));
}

#[test]
fn canonical_authority_is_required_at_guard() {
    assert!(valid(
        &request("push.example.test", global()),
        IpPolicy::GlobalOnly
    ));
    for host in [
        "",
        "127.0.0.1",
        "user@push.example.test",
        "push.example.test/x",
    ] {
        assert!(
            !valid(&request(host, global()), IpPolicy::GlobalOnly),
            "{host}"
        );
    }
    for host in ["2130706433", "0x7f000001", "PUSH.EXAMPLE.TEST", "[::1]"] {
        assert!(
            !valid(&request(host, global()), IpPolicy::GlobalOnly),
            "{host}"
        );
    }
}

#[test]
fn non443_target_port_is_preserved() {
    let mut req = request("push.example.test", global());
    req.port = 8443;
    assert!(valid(&req, IpPolicy::GlobalOnly));
}
