use super::*;
use std::net::{IpAddr, Ipv4Addr};

struct Public;
impl Resolver for Public {
    fn resolve(&self, _: &str) -> Result<Vec<IpAddr>, IoFailure> {
        Ok(vec![IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))])
    }
}

fn config() -> Config {
    Config {
        vapid_subject: "mailto:operator@example.com".into(),
        ttl_secs: 3600,
        topic: [7; 16],
        max_attempts: 2,
        batch: 100,
    }
}

impl Fixture {
    pub fn run<T: PushTransport>(&self, transport: &T, time: u64) -> Report {
        Sender {
            metadata: &self.metadata,
            cfg: &config(),
            resolver: &Public,
            transport,
            rng: &FixedRng(3),
            clock: &FixedClock(time),
        }
        .run_once()
        .unwrap()
    }
}
