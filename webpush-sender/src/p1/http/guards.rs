//! Negative transport tests: public route, bounds, endpoint pinning.
use super::cases::{PROGRAM_ID, edge, res};
use super::{HttpP1, MockEdge, P1Transport, Reply};

#[test]
fn unknown_program_id_is_rejected() {
    let mock = MockEdge::start(Reply::Ok(res(0, b"ok")), PROGRAM_ID, 1);
    let io = HttpP1::new(edge(mock.port, [0x24; 32])).unwrap();
    assert!(io.call(&[20]).is_err());
}

#[test]
fn request_bound_includes_routing_prefix() {
    let mut cfg = edge(9, PROGRAM_ID);
    cfg.max_request_bytes = 32;
    assert!(HttpP1::new(cfg).unwrap().call(&[20]).is_err());
}

#[test]
fn oversized_and_non_ok_statuses_fail_closed() {
    let mock = MockEdge::start(Reply::Oversized, PROGRAM_ID, 1);
    let mut cfg = edge(mock.port, PROGRAM_ID);
    cfg.max_response_bytes = 32;
    assert!(HttpP1::new(cfg).unwrap().call(&[20]).is_err());
    let ok = MockEdge::start(Reply::Oversized, PROGRAM_ID, 1);
    let mut roomy = edge(ok.port, PROGRAM_ID);
    roomy.max_response_bytes = 16_384;
    assert!(HttpP1::new(roomy).unwrap().call(&[20]).is_ok());
    for status in [302, 401, 500] {
        let mock = MockEdge::start(Reply::Status(status), PROGRAM_ID, 1);
        assert!(
            HttpP1::new(edge(mock.port, PROGRAM_ID))
                .unwrap()
                .call(&[20])
                .is_err()
        );
    }
}

#[test]
fn only_pinned_loopback_endpoint_is_accepted() {
    let mut cfg = edge(1, PROGRAM_ID);
    cfg.ip = "8.8.8.8".parse().unwrap();
    assert!(HttpP1::new(cfg).is_err());
    let cfg = edge(0, PROGRAM_ID);
    assert!(HttpP1::new(cfg).is_err());
    let url = edge(9, PROGRAM_ID).url();
    assert!(url.starts_with("http://127.0.0.1:9/"));
    assert!(url.ends_with("/"));
}
