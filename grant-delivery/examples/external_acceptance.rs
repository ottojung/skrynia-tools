//! Opt-in, fail-closed external Web Push acceptance for the shared grant
//! contract. Exactly one real send is allowed, and only with an explicit
//! disposable fixture. No P1/P2 path, no production transport mode.
//!
//! The provider subscription must already be registered by the shared guest
//! in `state.json`; this executable binds to that exact record and writes the
//! ordinary receipt for the guest to fold. It never mutates `state.json`.
//!
//! Usage:
//!   GRANT_EXTERNAL_PUSH_ACCEPTANCE=1 cargo run --example external_acceptance -- \
//!     --state /path/state.json --receipts /path/receipts \
//!     --fixture /path/fixture.json [--evidence /path/evidence.json]
use grant_delivery::{
    Fixture, GrantSenderConfig, OPT_IN, Outcome, ReceiptStore, Sender, apply, due_record, opt_in,
    parse_fixture, parse_state, receipt_name, record_hash, sha256_hex, vapid_key,
};
use serde_json::json;
use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::{Read, Write},
    net::{IpAddr, ToSocketAddrs},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use webpush_sender::{
    error::IoFailure,
    pump::Clock,
    push::{HttpsTransport, Rng},
    sub::{Resolver, validate_url},
};

struct Fail {
    code: i32,
    text: String,
}
impl Fail {
    fn new(code: i32, text: impl Into<String>) -> Self {
        Self {
            code,
            text: text.into(),
        }
    }
}
impl From<webpush_sender::Error> for Fail {
    fn from(e: webpush_sender::Error) -> Self {
        Self::new(4, format!("{e:?}"))
    }
}
impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Self {
        Self::new(3, e.to_string())
    }
}

struct OsRng;
impl Rng for OsRng {
    fn fill(&self, out: &mut [u8]) {
        fs::File::open("/dev/urandom")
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
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, IoFailure> {
        let out: Vec<IpAddr> = (host, 443u16)
            .to_socket_addrs()
            .map_err(|_| IoFailure)?
            .map(|a| a.ip())
            .collect();
        if out.is_empty() {
            return Err(IoFailure);
        }
        Ok(out)
    }
}

struct Args {
    state: PathBuf,
    receipts: PathBuf,
    fixture: PathBuf,
    evidence: Option<PathBuf>,
}

fn args() -> Result<Args, Fail> {
    let mut state = None;
    let mut receipts = None;
    let mut fixture = None;
    let mut evidence = None;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || {
            it.next()
                .ok_or_else(|| Fail::new(3, format!("{arg} needs a value")))
        };
        match arg.as_str() {
            "--state" => state = Some(PathBuf::from(value()?)),
            "--receipts" => receipts = Some(PathBuf::from(value()?)),
            "--fixture" => fixture = Some(PathBuf::from(value()?)),
            "--evidence" => evidence = Some(PathBuf::from(value()?)),
            other => return Err(Fail::new(3, format!("unknown argument {other:?}"))),
        }
    }
    Ok(Args {
        state: state.ok_or_else(|| Fail::new(3, "--state is required"))?,
        receipts: receipts.ok_or_else(|| Fail::new(3, "--receipts is required"))?,
        fixture: fixture.ok_or_else(|| Fail::new(3, "--fixture is required"))?,
        evidence,
    })
}

fn topic16(text: &str) -> Result<[u8; 16], Fail> {
    if text.len() != 32 {
        return Err(Fail::new(3, "topic must be 32 hex characters"));
    }
    let mut out = [0u8; 16];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[2 * i..2 * i + 2], 16)
            .map_err(|_| Fail::new(3, "topic must be hex"))?;
    }
    Ok(out)
}

fn fixture(path: &Path) -> Result<Fixture, Fail> {
    let size = fs::metadata(path)?.len();
    if size > grant_delivery::external::MAX_FIXTURE as u64 {
        return Err(Fail::new(3, "fixture is too large"));
    }
    let bytes = fs::read(path)?;
    Ok(parse_fixture(&bytes)?)
}

fn guest_state(path: &Path) -> Result<(Vec<u8>, grant_delivery::PushSnapshot), Fail> {
    let raw = fs::read(path)?;
    let value: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| Fail::new(3, "state.json is not JSON"))?;
    if !value.get("grants").is_some_and(|v| v.is_object()) {
        return Err(Fail::new(3, "state.json is not a shared guest snapshot"));
    }
    let snapshot = parse_state(&raw)?;
    Ok((raw, snapshot))
}

fn write_evidence(path: &Path, bytes: &[u8]) -> Result<(), Fail> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

fn run() -> Result<(), Fail> {
    if !opt_in(std::env::var(OPT_IN).ok().as_deref()) {
        return Err(Fail::new(
            2,
            format!("{OPT_IN}=1 is required; no acceptance is implied by this executable existing"),
        ));
    }
    let args = args()?;
    let fixture = fixture(&args.fixture)?;
    let (raw, snapshot) = guest_state(&args.state)?;
    let cfg = GrantSenderConfig {
        push_state: args.state.clone(),
        receipt_dir: args.receipts.clone(),
        vapid_subject: fixture.vapid_subject.clone(),
        ttl_secs: fixture.ttl_secs,
        topic: topic16(&fixture.topic)?,
        max_attempts: fixture.max_attempts,
        batch: 1,
    };
    if !cfg.validate() {
        return Err(Fail::new(3, "invalid sender config"));
    }
    let store = ReceiptStore::open(cfg.receipt_dir.clone())?;
    // Fold already-published receipts before selecting the due wake, exactly
    // as the sender and guest do.
    let mut folded = snapshot;
    for (_, receipt) in store.list()? {
        let _ = apply(&mut folded, &receipt, cfg.max_attempts);
    }
    let clock = OsClock;
    let (id, wake, record) = due_record(&folded, &fixture, clock.now_ms())?;
    if wake.attempts.saturating_add(1) >= cfg.max_attempts {
        return Err(Fail::new(
            4,
            "no retry headroom; a transient provider failure would retire the subscription",
        ));
    }
    // Full SSRF check before any socket: HTTPS, canonical host, global IP.
    let target = validate_url(&record.endpoint, &OsResolver)?;
    let vapid = folded
        .vapid
        .clone()
        .ok_or_else(|| Fail::new(4, "shared guest snapshot has no VAPID key"))?;
    let _ = vapid_key(&vapid)?;
    let before: HashSet<_> = store.list()?.into_iter().map(|(path, _)| path).collect();
    let transport = HttpsTransport::production();
    let sender = Sender {
        cfg: &cfg,
        resolver: &OsResolver,
        transport: &transport,
        rng: &OsRng,
        clock: &clock,
    };
    let report = sender.run_once(&store)?;
    if report.due != 1 {
        return Err(Fail::new(
            6,
            format!("expected one due send, got {}", report.due),
        ));
    }
    let fresh: Vec<_> = store
        .list()?
        .into_iter()
        .filter(|(path, _)| !before.contains(path))
        .collect();
    if fresh.len() != 1 {
        return Err(Fail::new(
            6,
            format!("expected one new receipt, got {}", fresh.len()),
        ));
    }
    let receipt = &fresh[0].1;
    let expected = record_hash(
        &record.endpoint,
        &record.keys.p256dh,
        &record.keys.auth,
        &record.cap_hash,
    );
    if receipt.id != id
        || receipt.generation != wake.generation
        || receipt.record_hash != expected
        || fresh[0].0.file_name().and_then(|n| n.to_str()) != Some(receipt_name(receipt).as_str())
    {
        return Err(Fail::new(6, "receipt does not match the fixture wake"));
    }
    if fs::read(&args.state)? != raw {
        return Err(Fail::new(
            6,
            "state.json changed during acceptance; keep the guest quiescent",
        ));
    }
    let evidence = json!({
        "schema": "skrynia-grant-external-acceptance-evidence/v1",
        "realSends": 1,
        "production": false,
        "providerHost": target.host,
        "endpointSha256": fixture.endpoint_sha256,
        "p256dhSha256": fixture.p256dh_sha256,
        "authSha256": fixture.auth_sha256,
        "stateSha256": sha256_hex(&raw),
        "receiptName": receipt_name(receipt),
        "outcome": receipt.outcome,
        "generation": receipt.generation,
        "attempts": receipt.attempts,
        "nextAt": receipt.next_at,
        "recordHash": receipt.record_hash,
        "senderCrateVersion": env!("CARGO_PKG_VERSION"),
    });
    println!("provider host: {}", target.host);
    println!("receipt: {}", receipt_name(receipt));
    println!("outcome: {:?}", receipt.outcome);
    println!("state.json unchanged: {}", args.state.display());
    println!("EXTERNAL_ACCEPTANCE_EVIDENCE={evidence}");
    if let Some(path) = &args.evidence {
        write_evidence(path, format!("{evidence}\n").as_bytes())?;
    }
    match receipt.outcome {
        Outcome::Ack => Ok(()),
        other => Err(Fail::new(
            5,
            format!(
                "provider did not accept the message (receipt {other:?}); do not retry in this run"
            ),
        )),
    }
}

fn main() {
    if let Err(fail) = run() {
        eprintln!("FAIL_CLOSED({}): {}", fail.code, fail.text);
        std::process::exit(fail.code);
    }
}
