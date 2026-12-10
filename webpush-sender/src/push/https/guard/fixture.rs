//! Path delimiters and the feature-gated loopback fixture contract.
use super::support::{global, request};
use super::{IpPolicy, valid};
use std::net::{IpAddr, Ipv4Addr};

#[test]
fn path_delimiters_and_fixture_contract() {
    let mut req = request("push.example.test", global());
    for path in ["/x#y", "/x\\y", "x", "/x\ny"] {
        req.path = path.into();
        assert!(!valid(&req, IpPolicy::GlobalOnly), "{path}");
    }
    req.path = "/x".into();
    req.ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
    assert!(!valid(&req, IpPolicy::GlobalOnly));
    #[cfg(feature = "test-transport")]
    {
        assert!(valid(&req, IpPolicy::Fixture(8443)));
        req.host = "127.0.0.1".into();
        assert!(!valid(&req, IpPolicy::Fixture(8443)));
    }
}
