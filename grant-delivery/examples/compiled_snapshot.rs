//! Durable example executable: run the real sender against a guest-shaped
//! compiled snapshot and exercise ack/retry/retire receipts with an injected
//! fake HTTPS transport. No network, no production transport, no test mode.
//!
//! Self-contained (default) mode compiles a snapshot with three subscriptions
//! whose endpoints map to ack, retry and retire. With `--state PATH` it runs
//! against an actual guest-produced `state.json` (for example from
//! `grant-service/guest/tests/real_guest.py`) and writes real receipt files
//! into the service receipt directory.
//!
//! Usage:
//!   cargo run --example compiled_snapshot
//!   cargo run --example compiled_snapshot -- --state /path/state.json \
//!       --receipts /path/receipts --status mixed
use base64ct::{Base64UrlUnpadded, Encoding};
use grant_delivery::testkit::{list_receipts, run_once};
use grant_delivery::{
    GrantSenderConfig, Keys, Pending, PushConfig, PushSnapshot, Receipt, Record, Vapid, apply,
    parse_state, receipt_name,
};
use p256::{SecretKey, elliptic_curve::sec1::ToEncodedPoint};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr},
    path::{Path, PathBuf},
};
use webpush_sender::{
    error::IoFailure,
    push::{PushRequest, PushTransport, Reply},
    sub::Resolver,
};

const GENERATION: u64 = 7;

struct FixedResolver;
impl Resolver for FixedResolver {
    fn resolve(&self, _: &str) -> Result<Vec<IpAddr>, IoFailure> {
        Ok(vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))])
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Ack,
    Retry,
    Retire,
    Mixed,
}

impl Script {
    fn parse(text: &str) -> Result<Self, String> {
        match text {
            "ack" => Ok(Self::Ack),
            "retry" => Ok(Self::Retry),
            "retire" => Ok(Self::Retire),
            "mixed" => Ok(Self::Mixed),
            _ => Err(format!("unknown status {text:?}")),
        }
    }
}

/// Injected transport. It never opens a socket; it only decides a status.
struct ScriptedTransport {
    script: Script,
    calls: RefCell<usize>,
}

impl ScriptedTransport {
    fn new(script: Script) -> Self {
        Self {
            script,
            calls: RefCell::new(0),
        }
    }

    fn status(&self, req: &PushRequest) -> u16 {
        match self.script {
            Script::Ack => 201,
            Script::Retry => 503,
            Script::Retire => 410,
            Script::Mixed => match req.path.as_str() {
                "/ack" => 201,
                "/retry" => 503,
                "/retire" => 410,
                _ => match *self.calls.borrow() % 3 {
                    1 => 201,
                    2 => 503,
                    _ => 410,
                },
            },
        }
    }
}

impl PushTransport for ScriptedTransport {
    fn send(&self, req: &PushRequest) -> Result<Reply, IoFailure> {
        *self.calls.borrow_mut() += 1;
        Ok(Reply {
            status: self.status(req),
            retry_after_ms: None,
        })
    }
}

fn b64(bytes: &[u8]) -> String {
    Base64UrlUnpadded::encode_string(bytes)
}

fn p256_keys(seed: u8) -> (String, String) {
    let secret = SecretKey::from_slice(&[seed; 32]).expect("fixed scalar");
    (
        b64(secret.public_key().to_encoded_point(false).as_bytes()),
        b64(&[seed; 16]),
    )
}

fn vapid() -> Vapid {
    let secret = SecretKey::from_slice(&[5u8; 32]).expect("fixed scalar");
    Vapid {
        private_key: b64(&[5u8; 32]),
        public_key: b64(secret.public_key().to_encoded_point(false).as_bytes()),
    }
}

fn hex_id(c: char) -> String {
    c.to_string().repeat(32)
}

fn record(id: &str, path: &str) -> Record {
    let (p256dh, auth) = p256_keys(7);
    Record {
        id: id.to_owned(),
        grant_id: "d".repeat(32),
        locations: "feedback.*".to_owned(),
        events: vec!["create".to_owned()],
        endpoint: format!("https://push.example.com{path}"),
        keys: Keys { p256dh, auth },
        cap_hash: "f".repeat(64),
    }
}

/// A guest-shaped compiled snapshot: opaque grants plus the exact nested push
/// object the real guest serializes.
fn compiled_state() -> serde_json::Value {
    let mut subscriptions = BTreeMap::new();
    let mut outbox = BTreeMap::new();
    for (id, path) in [
        (hex_id('a'), "/ack"),
        (hex_id('b'), "/retry"),
        (hex_id('c'), "/retire"),
    ] {
        subscriptions.insert(id.clone(), record(&id, path));
        outbox.insert(
            id,
            Pending {
                generation: GENERATION,
                attempts: 0,
                next_at: 0,
            },
        );
    }
    let push = PushSnapshot {
        vapid: Some(vapid()),
        config: PushConfig {
            max_subscriptions: 2_000,
            max_outbox: 10_000,
        },
        subscriptions,
        outbox,
        generation: GENERATION,
    };
    serde_json::json!({
        "grants": {"opaque": "guest-owned state stays opaque to the sender"},
        "push": push,
    })
}

struct Args {
    state: Option<PathBuf>,
    receipts: Option<PathBuf>,
    script: Script,
}

fn args() -> Result<Args, String> {
    let mut out = Args {
        state: None,
        receipts: None,
        script: Script::Mixed,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--state" => out.state = Some(it.next().ok_or("--state needs a path")?.into()),
            "--receipts" => out.receipts = Some(it.next().ok_or("--receipts needs a path")?.into()),
            "--status" => out.script = Script::parse(&it.next().ok_or("--status needs a value")?)?,
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    Ok(out)
}

fn write_compiled(dir: &Path) -> PathBuf {
    let state = dir.join("state.json");
    std::fs::write(
        &state,
        serde_json::to_vec(&compiled_state()).expect("snapshot"),
    )
    .expect("write snapshot");
    state
}

fn receipt_line(r: &Receipt) -> String {
    format!(
        "{:?} generation={} attempts={} nextAt={} file={}",
        r.outcome,
        r.generation,
        r.attempts,
        r.next_at,
        receipt_name(r)
    )
}

/// Only clean up the self-contained scratch directory, never a caller's state.
fn scratch_dir(state: &Path) -> Option<PathBuf> {
    state
        .parent()
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("grant-delivery-compiled-snapshot-"))
        })
        .map(Path::to_path_buf)
}

fn err(e: webpush_sender::Error) -> String {
    format!("{e:?}")
}

fn main() -> Result<(), String> {
    let args = args()?;
    let state = match args.state {
        Some(path) => path,
        None => {
            let scratch = std::env::temp_dir().join(format!(
                "grant-delivery-compiled-snapshot-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&scratch);
            std::fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;
            write_compiled(&scratch)
        }
    };
    let receipts = args.receipts.unwrap_or_else(|| {
        state
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("receipts")
    });
    let raw = std::fs::read(&state).map_err(|e| format!("{}: {e}", state.display()))?;
    let snapshot = parse_state(&raw).map_err(err)?;
    let cfg = GrantSenderConfig {
        push_state: state.clone(),
        receipt_dir: receipts.clone(),
        vapid_subject: "mailto:ops@example.invalid".to_owned(),
        ttl_secs: 60,
        topic: [2u8; 16],
        max_attempts: 12,
        batch: 32,
    };
    if !cfg.validate() {
        return Err("invalid sender config".to_owned());
    }
    let transport = ScriptedTransport::new(args.script);
    let report = run_once(&cfg, &FixedResolver, &transport, 1_000, 9).map_err(err)?;
    println!(
        "sender: due={} acked={} retried={} retired={} (fake transport, no network)",
        report.due, report.acked, report.retried, report.retired
    );
    let mut folded = snapshot;
    let receipts = list_receipts(&receipts).map_err(err)?;
    for receipt in &receipts {
        println!("receipt: {}", receipt_line(receipt));
        println!(
            "guest-fold: {:?}",
            apply(&mut folded, receipt, cfg.max_attempts)
        );
    }
    if receipts.is_empty() {
        return Err("no receipts were produced".to_owned());
    }
    // The sender never writes the authoritative snapshot.
    let after = std::fs::read(&state).map_err(|e| e.to_string())?;
    if after != raw {
        return Err("sender mutated the authoritative snapshot".to_owned());
    }
    println!("state.json unchanged: {}", state.display());
    println!("receipts: {}", cfg.receipt_dir.display());
    if let Some(scratch) = scratch_dir(&state) {
        let _ = std::fs::remove_dir_all(scratch);
    }
    Ok(())
}
