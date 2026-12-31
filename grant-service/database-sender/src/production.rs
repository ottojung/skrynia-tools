use super::{Config, Sender};
use skrynia_grant_database::Metadata;
use skrynia_sqlite_provider::Database;
use std::{
    io::Read,
    net::{IpAddr, ToSocketAddrs},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use webpush_sender::{
    clock::Clock,
    error::IoFailure,
    push::{HttpsTransport, Rng},
    sub::Resolver,
};

struct OsRng;
impl Rng for OsRng {
    fn fill(&self, out: &mut [u8]) {
        std::fs::File::open("/dev/urandom")
            .expect("os rng")
            .read_exact(out)
            .expect("os rng read");
    }
}
struct OsClock;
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
struct OsResolver;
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
/// One supervised provider worker; owns no SQL transaction during network I/O.
pub fn run(database: Database, cfg: Config, poll: u64) -> Result<(), super::Error> {
    if !cfg.validate() || poll == 0 {
        return Err(super::Error::Configuration);
    }
    let metadata = Metadata::new(database);
    let transport = HttpsTransport::production();
    let sender = Sender {
        metadata: &metadata,
        cfg: &cfg,
        resolver: &OsResolver,
        transport: &transport,
        rng: &OsRng,
        clock: &OsClock,
    };
    loop {
        let report = sender.run_once()?;
        if report.due != 0 {
            println!("webpush: {report:?}");
        }
        OsClock.sleep_ms(poll);
    }
}
