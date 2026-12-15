use super::keys::{keys, vapid};
use crate::{
    Caps, Delivery, DeliveryPolicy, Pending, Record, deliver,
    testkit::{FixedClock, FixedRng},
    vapid_key,
};
use std::net::{IpAddr, Ipv4Addr};
use webpush_sender::{error::IoFailure, push::PushTransport, sub::Resolver};

pub struct Address(pub Vec<IpAddr>);
impl Resolver for Address {
    fn resolve(&self, _: &str) -> Result<Vec<IpAddr>, IoFailure> {
        Ok(self.0.clone())
    }
}
pub fn public() -> Address {
    Address(vec![IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))])
}
pub fn record() -> Record {
    Record {
        id: "a".repeat(32),
        grant_id: "b".repeat(32),
        locations: "a/*".into(),
        events: vec!["create".into()],
        endpoint: "https://push.example.com/sub".into(),
        keys: keys(),
        cap_hash: "f".repeat(64),
    }
}
pub fn send<R: Resolver, T: PushTransport>(r: &Record, resolver: &R, transport: &T) -> Delivery {
    deliver(
        r,
        &Pending {
            generation: 4,
            attempts: 1,
            next_at: 0,
        },
        &vapid_key(&vapid()).unwrap(),
        Caps {
            policy: DeliveryPolicy {
                vapid_subject: "mailto:ops@example.invalid",
                ttl_secs: 60,
                topic: &[2; 16],
            },
            resolver,
            transport,
            rng: &FixedRng(3),
            clock: &FixedClock(1000),
        },
    )
}
