# Skrynia v3 native web administration (front-end)

**Transport:** public Program 0 invocation is the 32-byte routing ID followed
by the ordinary native service payload. The program ID is not a credential.
The previous global-token and trusted-gateway architecture is withdrawn.

Independent, static browser administration front-end for Skrynia v3. It is
hosted as ordinary read-only static assets on a trusted origin such as
`https://tools.a.vau.place` (static-host infrastructure is tracked separately;
this directory contains only the app).

## Architecture boundary

- **Kernel:** generic binary executor with two directional FDs. It knows
  only the operator-supplied root WASM, not application protocols or IDs.
- **Program 0:** reads the 32-byte public program ID, selects the executable
  from the cooperative disk repository (with advisory RAM caching), and
  evaluates it with the remaining opaque payload. It has no authentication,
  special management opcodes, or transport-specific assumptions.
- **Ordinary service:** application data, versions, grants and CAS pointers
  live in the selected program, which enforces its own capabilities.
- **HTTP hosting:** a same-origin reverse proxy may forward the bytes to the
  kernel unchanged. It need not inject credentials or perform authentication.
- **No v2 compatibility:** no `/store`, `/grants`, GET/HEAD facade or other
  retired HTTP routes are used.
- **Grant view:** `grant.html` + `grant_admin.js` + `grant.js` form an ordinary
  static client of the shared grant interface (same operations as every app
  and the grant CLI). `grant_install.js` installs a local file tree using only
  ordinary `create`/`modify` operations. The operator supplies the endpoint,
  program ID and grant credentials per session; tokens are never persisted.
  See [grant client](../docs/grant-client.md).

## Status

- **Transport/protocol:** fail-closed without a valid configured program ID.
  The client constructs the public routing prefix. Program 0 does not interpret
  native service opcodes or application capabilities.
- **Capabilities implemented in front-end logic:** list all application IDs,
  list all sealed ready releases, inspect sealed release identity, and
  atomically activate or roll back to any ready release by compare-and-swap of a
  single fixed-size active pointer only (O(1) in version count and asset bytes).
  Conflicts are reported explicitly; no release assets or application data are
  copied or migrated. These operations are enforced by the compiled ordinary
  nonzero service, not by Program 0.
- **Vault:** encrypted local/browser vault (PBKDF2-SHA256 + AES-256-GCM, vault
  context bound as AAD). The access secret is never sent to a server, stored in
  public release assets or logged. It is a local UI secret, not server authority. Native operation authority comes from
  ordinary-service capabilities, not from the browser vault.
- **Testing:** deterministic fake-capability tests cover app discovery/history,
  manifest inspection, O(1) pointer CAS activation/rollback in both directions,
  conflict and invalid-state handling, vault crypto/session behavior, and
  fail-closed defaults. Injected fake capabilities are test doubles only: they
  do not demonstrate that a native Program 0 or ordinary service
  backend exists or is authorized. Real kernel + Program 0 + service end-to-end
  qualification of this transport is provided by
  `tests/web-admin-v3/real_native_e2e/run.mjs` against pinned compiled artifacts
  (host-local HTTP, disposable ordinary-service credentials). The
  `Public program ID admin acceptance` CI workflow independently builds the
  pinned kernel and guests and exercises the updated transport. Earlier
  gateway-based acceptance evidence is historical, not exact-head proof.

## Integration contract (wired adapter)

`native_bootstrap.js` (loaded before `main.js`) installs
`window.__skryniaV3AdminCapabilities` from operator-provisioned runtime session
authority `window.__skryniaNativeSession = {endpoint, programId, readCap, adminCap}`. With
no such session the shipped UI keeps its fail-closed default. The authority is
never stored in a static bundle, URL, release manifest or log. The public
program ID is only a routing name; the proxy forwards the body unchanged.

`native_capabilities.js` implements the semantic operations over the compiled
ordinary-P1 admin ABI through `createProgramPostTransport`. Opcodes 6/7
(`AppPut`/`AppGet`) are **never** emitted; releases are no longer simulated with
client-side appdata JSON:

- `listApps()` sends `LIST_PROGRAMS` (14), paginated, and returns the sealed
  service's 32-byte application/invoke IDs as lowercase hex. There is no app
  listing among opcodes 9-13, so 14 is the native app-ID operation.
- `getAppState()` sends `GET_ACTIVE` (12) for the 42-byte live pointer record
  (`version=3 || live || 32-byte hash || u64 LE revision`) and `LIST_VERSIONS`
  (13), paginated, for all ready content hashes.
- `getReleaseManifest()` exposes an **identity-only** manifest: the compiled
  service stores sealed code hashes, not static file metadata, so no commit,
  repository or file list is fabricated. The UI labels it accordingly.
- `stageRelease()` / `sealRelease()` send `STAGE` (9) and `SEAL` (10) for the
  operator provisioning flow. An unstaged or unsealed hash is absent from the
  ready list and cannot be activated.
- `activateRelease()` issues exactly one `ACTIVATE` (11) frame: 32-byte admin
  capability, `u64 LE` expected revision and 32-byte target hash. The compiled
  service enforces the O(1) CAS on the fixed-size pointer, so A-B-A rollback to
  any earlier/later ready version advances the revision and rejects stale or
  replayed revisions. A malformed plan is rejected locally before the CAS.
  A lost ACK, HTTP 5xx or malformed 2xx response is reported with
  `code: 'uncertain'`, distinct from a definitive `conflict`, `invalid_state`
  or `unauthorized` service denial. The controller blocks further
  activation for that app until an explicit refresh of authoritative state;
  it never auto-retries or spends a second CAS on an unknown outcome.

No Program 0 opcodes, v2 facade or CLI were added. The operator provisions the
public routing ID, the service invoke/read ID and admin capability out of band; optional
`session.adminCaps` maps invoke-ID hex to admin-capability hex for
multi-application administration. Server-only publication/operator credentials never enter the browser.

`window.__skryniaV3AdminCapabilities` may be injected as an object or factory
returning a semantic capability adapter:

- `listApps(): Promise<string[]>`
- `getAppState(app): Promise<{name, active, pointerVersion, versions:[{id, ready, usable, error, commit, repo, files}]}>`
- `getReleaseManifest(app, releaseId): Promise<normalized manifest>`
- `activateRelease(app, releaseId, {expectedActive, expectedPointerVersion}): Promise<{app, active, pointerVersion}>`

A qualified adapter translates these operations into the authorized request
protocol of the ordinary WASM service and sends a binary POST with the public
routing prefix. Never place private mutation credentials in public JS, URLs,
or logs. Without a valid adapter and program ID, the UI fails closed.

## Program 0 binary framing

```text
POST body = 32-byte public program ID || opaque service payload
```

There is no version byte or global token in the Program 0 prefix. The version
byte inside the service payload belongs to that service. Unknown or truncated
routing IDs fail before execution. A public routing ID confers no authority
over an existing capability-protected object.

`tests/web-admin-v3/management/p0_framing_decode.mjs` checks exact framing and local
validation. The real-kernel fixture checks unknown IDs, malformed framing,
service authorization and byte-exact invocation.

## Browser vault concurrency

Encrypted localStorage vault updates require the standard same-origin Web
Locks API. Every compare-and-swap save holds an exclusive lock across the
read/compare/write sequence; without Web Locks the UI rejects vault
initialization/unlock rather than pretending separate tabs are serialized.
Locking the vault invalidates its active session and clears UI password
fields, though JavaScript strings cannot be guaranteed to be physically
zeroized. Automated tests use a deterministic fake lock; actual multi-tab
browser behavior remains a release qualification gate.

## Tests

Run from repository root:

```sh
node tests/web-admin-v3/vault/crypto_vault.mjs
node tests/web-admin-v3/app_history_activation.mjs
node tests/web-admin-v3/fail_closed.mjs
node tests/web-admin-v3/vault/browser_vault_lock.mjs
node tests/web-admin-v3/management/p0_framing_decode.mjs
node tests/web-admin-v3/native_capabilities.mjs
node tests/web-admin-v3/activation/uncertain_activation.mjs
```

The last two are deterministic wire-contract tests for the real admin opcodes
and fail-closed reconciliation; they use injected fakes and prove no backend.

Real native HTTP qualification against the pinned compiled kernel + P0 +
ordinary service (host-local, exact pins required):

```sh
node tests/web-admin-v3/real_native_e2e/run.mjs          # transport/P0 framing
node tests/web-admin-v3/real_native_e2e/p1_admin_adapter.mjs  # shipped adapter -> real P1 admin ABI
```

Real Chromium UI-to-native end-to-end against the same pinned compiled stack,
from an independently hosted static origin (no simulator or fake adapter):

```sh
node tests/web-admin-v3/real_native_e2e/chromium.mjs
```

## Native release identity and ABA safety

Version identifiers are 64 lowercase hexadecimal digits (SHA-256), matching
the separate static-release packager and 32-byte native program identifiers.
Release manifests use the native schema skrynia-native-static-v1 with app,
release and files fields, not the withdrawn legacy application format.

Every activation must include both the expected active release and the
expected pointer revision. An A->B->A switch must invalidate an older
request that still expects A; checking only the active release is unsafe.
The injected/native adapter must preserve a durable revision/nonce-backed
compare-and-swap token enforced by the ordinary nonzero service. The in-memory fake validates only this front-end contract; it does
not establish durable native service execution or authorization, and Program 0
performs no activation or authorization itself.
