# Remote FFI provider for the concurrent grant service

The public HTTP server is the unmodified generic ABI 3.3 Skrynia kernel.
A separate trusted provider process runs SQLite, hard-link publication,
WebPush and storage reclamation. Program 0 and the grant WASM implement all
public dispatch and grant policy. Only private typed scalar FFI calls cross
the provider network; SQL payloads and results use OS-backed shared RAM.
The provider has no public grant or administrative route.

The provider can also copy its data to other hosts and hand over to them. See
[replication](../replication/README.md) for setup and operator commands.

## Disposable or new installation

Build the provider, grant guest, generic kernel and matching Program 0
from the pinned revisions. Provision distinct private operator/user,
database, publication-stage and public directories; the publication
source is the user root's `grant-service/versions`. Create it and
`p0-programs` before starting. Mount the same private host tmpfs directory
in both containers (same owner UID, mode 0700). No ticket mailbox is used.

Initialize an **absent** database and an absent private credential file:

    skrynia-grant-database-host init DATABASE ROOT_CREDENTIALS

Set `SKRYNIA_MAX_STAGING_BYTES` and `SKRYNIA_MAX_STAGING_UPLOADS` at init
if the defaults (20 GB and 1024 tracked stages) do not suit the volume.
These are persisted logical limits, not a filesystem quota.

Both files are created exclusively with mode 0600. The credential file has
two lines: root grant ID and root issuer token. Never put it in a public or
served directory. The root issuer is also recoverable through the local
operator command `root DATABASE NEW_CREDENTIAL_FILE`. Issue a root user token
via the ordinary authenticated grant operation, not a special public route.
Root revocation is durable, including across ordinary server restarts.
A revoked root may be recreated only by the explicit offline command
`bootstrap DATABASE NEW_CREDENTIAL_FILE`, which preserves existing objects,
VAPID identity and configuration.

With the instance stopped, install the trusted compiled grant guest under
`user/p0-programs/<program-id>.wasm`. Keep the chosen 32-byte public ID
stable. Start the provider first, then the generic kernel. The supplied
[compose.yaml](compose.yaml) is a two-container deployment template. The
provider uses `SKRYNIA_FFI_BIND`, `SKRYNIA_RAM_DIR`,
`SKRYNIA_GRANT_DATABASE`, the operator/user paths and publication roots.
Set `SKRYNIA_PUSH_SUBJECT` to the VAPID contact URI and
`SKRYNIA_PUSH_TOPIC_HEX` to a stable 16-byte topic. Defaults:
TTL 3600 seconds, max attempts 10, batch 100, poll 1000 ms
(configurable via `SKRYNIA_PUSH_TTL`, `SKRYNIA_PUSH_MAX_ATTEMPTS`,
`SKRYNIA_PUSH_BATCH`, `SKRYNIA_PUSH_POLL_MS`). The explicit subject
`disabled` is for disposable tests that must not send external notifications.
The reclaimer runs once per second, processing bounded batches of 100.
Both workers run inside the provider; a fatal worker failure exits it.
A database file lock prevents a second provider and offline bootstrap
from operating at the same time.

The kernel uses `SKRYNIA_SYSCALL_URL` pointing at the private FFI provider,
`SKRYNIA_RAM_DIR` pointing at the same tmpfs and
`SKRYNIA_ROOT_WASM` pointing at compiled Program 0. It creates a fresh
RAM instance before discovering the provider. Never publish the provider
port or share RAM with nginx. The version, stage and public directories
must share one filesystem and one mount in the provider container; the
database is outside these roots. The compose template mounts the single
operator-provisioned storage tree containing operator, user, db, stage and
public siblings, and exposes only user/operator subdirectories to the kernel.
Stop/restart both containers together (kernel first on shutdown, provider
first on startup); do not independently restart either container.
Asked to stop with SIGTERM, the provider finishes the calls that run, for at
most 8 seconds, and exits. A copy or deletion that this cuts off goes on after
the next start.
The provider pins a single live RAM inode and rejects stale attachments.

Qualification with disposable storage:

    python3 tests/qualify_http.py --host PROVIDER_BINARY --kernel KERNEL_BINARY --p0 PROGRAM0_WASM --guest GRANT_WASM
    python3 tests/qualify_browser.py --host PROVIDER_BINARY --kernel KERNEL_BINARY --p0 PROGRAM0_WASM --guest GRANT_WASM

    python3 tests/qualify_staging_retry.py --host PROVIDER_BINARY --kernel KERNEL_BINARY --p0 PROGRAM0_WASM --guest GRANT_WASM
    python3 tests/qualify_workers.py --host PROVIDER_BINARY --kernel KERNEL_BINARY --p0 PROGRAM0_WASM --guest GRANT_WASM
    python3 tests/qualify_streaming.py --host PROVIDER_BINARY --kernel KERNEL_BINARY --p0 PROGRAM0_WASM --guest GRANT_WASM --bytes 33554432
    python3 tests/qualify_backup.py --host PROVIDER_BINARY --kernel KERNEL_BINARY --p0 PROGRAM0_WASM --guest GRANT_WASM
    python3 tests/qualify_replication.py --host PROVIDER_BINARY --kernel KERNEL_BINARY --p0 PROGRAM0_WASM --guest GRANT_WASM
    python3 tests/qualify_containers.py --engine docker --host PROVIDER_BINARY --kernel KERNEL_BINARY --p0 PROGRAM0_WASM --guest GRANT_WASM --kernel-image KERNEL_IMAGE --provider-image PROVIDER_IMAGE

The container test requires the two supplied images to exist locally and
the disposable volume ownership to match the configured container UID
(default 1000:1000). Use `podman unshare python3 ... --map-fixture-owner`
with rootless Podman, or run the disposable fixture as root with that flag
for rootful Docker. The flag changes ownership only inside the newly
created fixture trees. The fixture verifies both container process UIDs and GIDs. It runs the full HTTP/restart contract with a separate
internal FFI network and a loopback-published kernel port. For development
only, `--dev-runtime-store /gnu/store --user 0:0` can bind-mount Guix-built
host binaries into a local base image with rootless mapped-root Podman.
That mode proves network and mount boundaries, not final image provenance
or production UID. The streaming fixture accepts sizes up to 10 GB, but
only run it with sufficient disposable filesystem capacity. GET verifies the complete immutable file before
emitting its success header; the streaming fixture scales its finite read
timeout with object size, rather than treating the 10 GB integrity test as
a fixed-duration latency benchmark.

These exercise separate real processes, compiled WASM, SQLite, shared RAM,
parallel requests, credentials, publication and crash/restart. The HTTP
fixture also races conflicting mutations through parallel clients: one key
created by eight unconditional creates, eight CAS replacements from the same
observed digest, a conditional replacement against a conditional delete, and
two delegations at one parent's metadata boundary each commit exactly one
winner and leak no staging. The staging
retry fixture discards one actual provider acknowledgement after a committed
reservation update and then one after an object commit. It proves that only
the former is replayed; the latter remains an unknown client outcome with
durable bytes preserved. The workers fixture drives the integrated sender:
a refused endpoint is retired, an unresolvable one backs off until its
attempt cap, and `--delivery-endpoint URL` adds one real HTTPS delivery to a
disposable public endpoint that returns 2xx.
For a stopped-state backup, stop the kernel and then the provider, and
capture the entire persistent storage tree in one private, hard-link-
preserving archive (mode 0600; no volatile RAM). The separate public tree
must be included.
Restore into a new empty storage tree, preserving ownership and links.
Validate the database, published bytes and credentials before serving.
With other hosts configured, see "A host was restored from a backup" in the
[replication guide](../replication/README.md).

The repository's `scripts/qualify-grant-service.sh KERNEL_CHECKOUT` is the
exact-pin build and qualification entry point used by the hosted workflow.
It requires Rust 1.93 with wasm32, Chromium and a working container engine.

No production migration is authorized by these commands. The init command
is not a legacy importer and refuses an existing database.
