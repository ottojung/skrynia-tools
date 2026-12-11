//! Operator-run trusted local sender for grant-scoped WebPush subscriptions.
use grant_delivery::{GrantSenderConfig, ReceiptStore, Sender, parse_state};
use serde::Deserialize;
use std::{
    io::Read,
    net::{IpAddr, ToSocketAddrs},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use webpush_sender::{
    Error, Result,
    clock::Clock,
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
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
    fn sleep_ms(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

struct OsResolver;
impl Resolver for OsResolver {
    fn resolve(
        &self,
        host: &str,
    ) -> core::result::Result<Vec<IpAddr>, webpush_sender::error::IoFailure> {
        let out: Vec<IpAddr> = (host, 443u16)
            .to_socket_addrs()
            .map_err(|_| webpush_sender::error::IoFailure)?
            .map(|a| a.ip())
            .collect();
        if out.is_empty() {
            return Err(webpush_sender::error::IoFailure);
        }
        Ok(out)
    }
}

#[derive(Deserialize)]
struct FileConfig {
    push_state: PathBuf,
    receipt_dir: PathBuf,
    vapid_subject: String,
    ttl_secs: u32,
    topic: String,
    max_attempts: u32,
    batch: usize,
    #[serde(default)]
    poll_ms: u64,
}

fn topic16(text: &str) -> Result<[u8; 16]> {
    if text.len() != 32 {
        return Err(Error::Config("topic"));
    }
    let mut out = [0u8; 16];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|_| Error::Config("topic"))?;
    }
    Ok(out)
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: grant_delivery <config.json>");
    let raw = std::fs::read(path).expect("config readable");
    let file: FileConfig = serde_json::from_slice(&raw).expect("config valid");
    let cfg = GrantSenderConfig {
        push_state: file.push_state,
        receipt_dir: file.receipt_dir,
        vapid_subject: file.vapid_subject,
        ttl_secs: file.ttl_secs,
        topic: topic16(&file.topic).expect("topic hex"),
        max_attempts: file.max_attempts,
        batch: file.batch,
    };
    assert!(cfg.validate(), "config valid");
    let bytes = std::fs::read(&cfg.push_state).expect("state readable");
    parse_state(&bytes).expect("state valid");
    let transport = HttpsTransport::production();
    loop {
        // Re-read every cycle: the guest may have advanced the snapshot.
        let store = ReceiptStore::open(cfg.receipt_dir.clone()).expect("receipt dir");
        let sender = Sender {
            cfg: &cfg,
            resolver: &OsResolver,
            transport: &transport,
            rng: &OsRng,
            clock: &OsClock,
        };
        let report = sender.run_once(&store).expect("delivery cycle");
        println!(
            "{}",
            serde_json::json!({
                "due": report.due,
                "acked": report.acked,
                "retried": report.retried,
                "retired": report.retired
            })
        );
        if file.poll_ms == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(file.poll_ms));
    }
}
