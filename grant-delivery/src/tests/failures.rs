use super::fixture::{Address, public, record, send};
use crate::Delivery;
use std::net::{IpAddr, Ipv4Addr};
use webpush_sender::{
    error::IoFailure,
    push::{FakeTransport, PushRequest, PushTransport, Reply},
    sub::Resolver,
};

struct Failed;
impl Resolver for Failed {
    fn resolve(&self, _: &str) -> Result<Vec<IpAddr>, IoFailure> {
        Err(IoFailure)
    }
}
impl PushTransport for Failed {
    fn send(&self, _: &PushRequest) -> Result<Reply, IoFailure> {
        Err(IoFailure)
    }
}

#[test]
fn private_resolution_dns_transport_and_crypto_failures_do_not_send_or_ack() {
    let mut r = record();
    let t = FakeTransport::new(201);
    let retry = Delivery::Retry {
        attempts: 2,
        next_at: 3000,
    };
    let private = Address(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]);
    assert_eq!(send(&r, &private, &t), retry);
    assert_eq!(send(&r, &Failed, &t), retry);
    assert!(t.requests().is_empty());
    assert_eq!(send(&r, &public(), &Failed), retry);
    r.keys.p256dh = "AAAA".into();
    assert_eq!(send(&r, &public(), &t), retry);
    assert!(t.requests().is_empty());
}

#[test]
fn mixed_resolution_pins_public_address_and_blocked_scheme_retires() {
    let mut r = record();
    let t = FakeTransport::new(201);
    let mixed = Address(vec![
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
    ]);
    assert_eq!(send(&r, &mixed, &t), Delivery::Ack);
    assert_eq!(t.requests()[0].ip, IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)));
    r.endpoint = "http://push.example.com/sub".into();
    assert_eq!(send(&r, &public(), &t), Delivery::Retire);
    assert_eq!(t.requests().len(), 1);
}
