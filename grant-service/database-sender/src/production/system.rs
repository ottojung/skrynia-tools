use std::{
    io::Read,
    net::{IpAddr, ToSocketAddrs},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use webpush_sender::{clock::Clock, error::IoFailure, push::Rng, sub::Resolver};

pub(super) struct OsRng;
impl Rng for OsRng {
    fn fill(&self, out: &mut [u8]) {
        std::fs::File::open("/dev/urandom")
            .expect("os rng")
            .read_exact(out)
            .expect("os rng read");
    }
}

pub(super) struct OsClock;
impl Clock for OsClock {
    fn now_ms(&self) -> u64 {
        u64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_millis(),
        )
        .expect("clock")
    }

    fn sleep_ms(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

pub(super) struct OsResolver;
impl Resolver for OsResolver {
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, IoFailure> {
        let ips: Vec<_> = (host, 443)
            .to_socket_addrs()
            .map_err(|_| IoFailure)?
            .map(|a| a.ip())
            .collect();
        if ips.is_empty() {
            Err(IoFailure)
        } else {
            Ok(ips)
        }
    }
}
