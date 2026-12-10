# Standalone least-privilege outbound WebPush sender

The independently operated sender consumes ordinary-service hints through
the public program-ID dispatcher. It has no Program 0 or kernel authority.

## Contract

- Consumes ordinary P1 ops under a distinct, writer-issued `Kind::Sender`
  grant: `HintList=20`, `HintRead=21`, `HintAck=22`, `SubFetch=23`.
- The sender capability is a 32-byte bearer scoped to one exact `(ns, key)`.
  No root/operator/browser token is compiled in or read from a browser.
- VAPID private key stays server-side (injected `SigningKey`). Only the JWT
  and the public verification key leave the process.
- Hint is only a wake-up: after `HintRead` the sender **re-reads** `SubFetch`
  for authoritative endpoint material before delivery (hint is not a commit
  proof, per PR64 staging contract).
- ACK only after successful delivery; replayed seqs re-deliver with the same
  `Topic` so push services dedupe idempotently. P1 ACK is already idempotent.
- Bounded payload (<=4096 B, equal to P1 `MAX_SUB_BYTES`), bounded hints,
  bounded subscriptions, bounded workers, bounded retries/backoff.
- All external effects are injected capabilities (`P1Transport`,
  `PushTransport`, `Resolver`, `Clock`, `Rng`). Tests use fake endpoints and
  disposable data; no external network. Feature-gated TLS tests use loopback.

## SSRF posture

HTTPS-only, any valid nonzero endpoint port, no userinfo or IP-literal host.
Select the first global unicast DNS answer, ignoring non-global addresses
(loopback, private, link-local, multicast, unspecified and special-use ranges).
DNS failures or no global answer are transient delivery failures, not permanent
subscription rejection. The chosen IP is pinned in
`Target` and handed to the transport; redirects are refused (fail closed),
stricter than revalidating each hop. Rebinding is defeated because resolution
happens once and the pinned address is what the transport connects to.

## Runtime

`src/main.rs` is a minimal operator-run standalone sender process. It uses
production-only transport/capabilities: `HttpsTransport::production()` over
`HttpP1`, `FileLedgerStore`, `OsResolver` (DNS), `OsClock`, and `OsRng`
(`/dev/urandom`). The test transport is feature-gated (`test-transport`) and is
not used by the executable.

### Configuration

The process reads config from the `WEBPUSH_SENDER_CONFIG` environment variable,
which must name a local JSON file. The config file must be a regular,
non-symlink file with mode `0600` (no group/other bits) and size <= 64 KiB.
Secrets are not formatted by `RuntimeConfig` or logged by the runtime; config
and fatal errors are logged as redacted static class labels only.

Required JSON fields:

- `endpoint`: `{ ip, port, program_id, timeout_ms, max_request_bytes, max_response_bytes }`
  for the loopback kernel and public 32-byte program ID (hex). The request
  body is the ID followed by the ordinary service frame. The request bound
  includes the 32-byte prefix. No gateway credentials are required.
- Pump/config: `sender_cap`, `ns`, `key`, `max_payload`, `max_attempts`,
  `base_backoff_ms`, `max_backoff_ms`, `ttl_secs`, `topic`, `vapid_sub`,
  `ledger_epoch` (validated by `Config::validate()`).
- `vapid_private_key`: 32-byte hex ES256 private key (server-side only).
- `ledger_dir`: private single-writer directory for durable ledger files.
- `poll_ms`: bounded poll interval, `250..=300000`.

Hex fields are hex-encoded bytes (`sender_cap`/`ns`/`vapid_private_key`: 32
bytes, `topic`: 16 bytes). Do not commit or log real operational config.

### Migration from the retired gateway configuration

Stop the old sender before changing its configuration. Keep its private
ledger directory and scope binding; do not reset the ledger merely because
the transport changed. Replace the old gateway endpoint fields with the
reviewed loopback kernel IP/port and the public ID of the ordinary service.
The old gateway capability is obsolete; it is not the program ID, sender
capability or management credential. Preserve the exact namespace/key,
sender grant, VAPID key and ledger epoch if the destination ordinary-service
state was migrated with those bindings intact. If they changed, reconcile
the scope and pending hints before starting the new sender. Verify a
disposable run and retain the previous configuration privately for rollback.
No real config belongs in this repository.

### Failure disposition

Permanent credential rejection (401/403 from the P1 HTTP endpoint or a push service)
is a redacted authentication error and stops the process; it is never
retried or masked as a transient transport I/O error. Other permanent statuses and
fatal config/wire/quota/uncertain-ledger classes also stop the process. P1(11)
Busy and 404/410 Gone are nonfatal: Busy gets bounded backoff, and Gone is
terminal for that one subscription only, without pruning endpoints or
withholding ACK from successful recipients. Transient cycles use saturating
backoff bounded by the configured `max_backoff_ms`.

### Single-writer lock and ledger directory

Before entering the loop, runtime validates `ledger_dir` is a directory with no
group/other mode bits. It acquires a persistent lock inode
`<ledger_dir>/sender.lock` with `File::try_lock()` and holds it for process
lifetime. It does not delete stale lock files. Ledger reads are bounded
(`take(MAX_LEDGER_BYTES+1)`), reject non-regular/symlink/FIFO files, and temp
commit writes use exclusive create with mode `0600`; dir-fsync failure after
rename is treated as uncertain durability.

### Disposable container qualification

Run qualification in a disposable container/VM with synthetic config only. Do
not mount or pass real operational credentials, production endpoints, or real
VAPID keys. Tests must not contact external endpoints.

The multi-stage `Dockerfile` in this directory builds the standalone binary in
a Rust stage and copies only the binary into a runtime stage. Build-time crate
resolution needs network; the runtime container is started with `--network=none`
and receives only a synthetic config plus a disposable ledger directory.

```sh
# build (network allowed for crates only); from repo root
podman build -t skrynia-sender-qualify -f webpush-sender/Dockerfile webpush-sender

# prepare disposable inputs; uid 10001 matches the runtime-stage user
umask 077
tmp=$(mktemp -d)
mkdir -p "$tmp/ledgers"
chmod 0700 "$tmp/ledgers"
chown 10001:10001 "$tmp/ledgers"
cat > "$tmp/config.json" <<'JSON'
{ "...synthetic fields only..." }
JSON
chmod 0600 "$tmp/config.json"
chown 10001:10001 "$tmp/config.json"

# run: no network, read-only root, synthetic config only
podman run --rm --network=none --read-only \
  -v "$tmp/config.json":/home/sender/config.json:ro \
  -v "$tmp/ledgers":/home/sender/ledgers \
  -e WEBPUSH_SENDER_CONFIG=/home/sender/config.json \
  skrynia-sender-qualify
```

Fill the example config with disposable/synthetic values and a locally
controlled P1 endpoint; never use real production secrets or public push endpoints.
`ledger_dir` inside the container must be `/home/sender/ledgers`. For an
actual-process qualification with a synthetic loopback P1 endpoint and exact exit
codes, use `ci/sender_process_review.py` against a freshly built
`target/release/webpush-sender` binary (the same script runs as a dedicated CI
job). It makes no external requests and records the binary SHA256.

## Validation

`cargo test --offline --lib --tests`: unit + fake-endpoint negative tests, real
ES256 VAPID sign/verify, RFC 8291 encryption round trip, SSRF negative matrix,
replay/backoff/re-read assertions, runtime config/lock/dir redaction checks, and
structural lint self-tests. `cargo fmt --all -- --check` and strict clippy
(`-D warnings -D clippy::correctness -D clippy::suspicious -D clippy::perf
-D clippy::complexity`) should pass. If clippy build scripts fail to load
`libgcc_s.so.1` in a Guix/rustup environment, set
`LD_LIBRARY_PATH` to include a directory providing `libgcc_s.so.1` (for example
`/usr/lib/x86_64-linux-gnu`) for the cargo invocation only.

Tests do not deploy or use real operational configuration.
