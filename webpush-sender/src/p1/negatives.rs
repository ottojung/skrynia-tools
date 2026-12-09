//! Test-only F2-F4 negatives for the loopback program-ID adapter.
use super::P1Transport;
use super::http::{HttpP1, MockEdge, PROGRAM_ID, Reply, edge, res};

#[test]
fn invalid_request_bounds_fail_at_construction() {
    let mut cfg = edge(9, PROGRAM_ID);
    cfg.max_request_bytes = 0;
    assert!(HttpP1::new(cfg).is_err());
    let mut cfg = edge(9, PROGRAM_ID);
    cfg.max_request_bytes = 16 * 1024 * 1024 + 1;
    assert!(HttpP1::new(cfg).is_err());
}

#[test]
fn ipv6_loopback_pinned_non_loopback_ipv6_rejected() {
    let mut local = edge(9, PROGRAM_ID);
    local.ip = "::1".parse().unwrap();
    assert_eq!(local.url(), "http://[::1]:9/");
    assert!(HttpP1::new(local).is_ok());
    let mut foreign = edge(9, PROGRAM_ID);
    foreign.ip = "2001:db8::1".parse().unwrap();
    assert!(HttpP1::new(foreign).is_err());
}

#[test]
fn redirect_with_location_is_not_followed() {
    let target = MockEdge::start(Reply::Ok(res(0, b"followed")), PROGRAM_ID, 1);
    let first = MockEdge::start(Reply::Redirect(target.port), PROGRAM_ID, 1);
    let io = HttpP1::new(edge(first.port, PROGRAM_ID)).unwrap();
    assert!(io.call(&[20]).is_err());
    assert_eq!(first.seen().len(), 1);
    assert!(target.seen().is_empty(), "redirect must not be followed");
}
