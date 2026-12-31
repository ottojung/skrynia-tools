use super::*;
use endpoint::Endpoint;
use std::{
    fs,
    net::{IpAddr, Ipv4Addr},
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use webpush_sender::push::HttpsTransport;

mod certificates;
mod endpoint;
/// The sender resolves and validates a global target as usual. Only this
/// test wrapper substitutes a loopback pin after validation; the real TLS
/// adapter still checks the original certificate identity, SNI and Host.
struct Loopback(HttpsTransport);
impl PushTransport for Loopback {
    fn send(&self, req: &PushRequest) -> Result<Reply, IoFailure> {
        assert_eq!(req.host, "example.com");
        assert_eq!(req.ip, IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)));
        let mut local = req.clone();
        local.ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        self.0.send(&local)
    }
}

#[test]
fn database_outbox_real_tls_retry_ack_and_retirement() {
    let endpoint = Endpoint::start();
    let ca = fs::read(endpoint.dir.path().join("ca.der")).unwrap();
    let transport = Loopback(HttpsTransport::for_test(&ca, endpoint.port, 3000));
    let f = Fixture::new();
    f.write("board/one");
    assert_eq!(f.run(&transport, 1000).retried, 1);
    assert_eq!(f.run(&transport, 1999).due, 0);
    assert_eq!(f.run(&transport, 2000).acked, 1);
    assert_eq!(f.run(&transport, 3000).due, 0);
    f.write("board/two");
    assert_eq!(f.run(&transport, 4000).retired, 1);
    f.write("board/three");
    assert_eq!(f.run(&transport, 5000).due, 0);
    assert_eq!(
        fs::read_to_string(endpoint.dir.path().join("seen.json")).unwrap(),
        "[503, 201, 410]"
    );
}
