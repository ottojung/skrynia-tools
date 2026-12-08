# Publication path inventory

Target integration path inventory; not a release approval. The explicit
`operator/` and `user/` namespaces are the K10 migration convention, pending
whole-stack qualification. Prefixes select existing private roots and do not
change paths relative to those roots or require relocating persisted data.

| Path / surface | Root | Kind | Publication status |
|---|---|---|---|
| `operator/security/publication-root.sha256` | private publication operator disk | publication credential verifier | never published; read only by the separate publication root |
| `user/p0-programs/<id>.wasm` | ordinary dispatcher user disk | executable repository | private; shared by dispatcher and management, not public static assets |
| `user/security/program-management.sha256` | dispatcher user disk | management verifier | private; independent management authority |
| `user/programs/operator.cap` | private user disk | test operator capability | private |
| `user/publication-requests/<8 hex>` | private root-writable user disk | request-only mailbox | create-only u32 ticket, bounded UTF-8 relative path, read-only to provider, removed by the root after the import |
| `user/programs/active/<id>.bin` | private user disk | mutable code pointer | private; revoke any public entry before replacement |
| `user/programs/blob/<hash>.bin` | private user disk | immutable sealed code | private |
| `user/programs/ready/<id>/<hash>.ready` | private user disk | ready marker | private |
| `user/programs/appdata/<cap>/<hash>.bin` | private user disk | application data | private, never published |
| `apps/<app>/...` | separate nginx root | releases, stable assets, active pointer | only publishable namespace; explicit syscall, never a storage alias |
| `operator/...`, `user/...` | qualified private roots | operator/security, user mailbox, user programs/data | never publishable; the root rejects both qualified tokens before writing a ticket or invoking the provider |

## Actual WASM publication lifecycle

`skrynia-publication-root` is a separate root WASM built from this repository.
It imports `syscall.publish`/`syscall.unpublish` directly, authenticates the
publication credential, validates generic path grammar and private-root exclusion,
writes the mailbox, invokes the import synchronously and returns the outcome.
Ordinary Program 0 does **not** import either publication syscall; children get no
publication authority. The outcome contract is in
[publication-root/README.md](../publication-root/README.md).

The merged `skrynia-apps/scripts/publish-static-v3.mjs` still POSTs directly to
the provider. That is an operator convenience path, **not** an actual WASM
lifecycle and not evidence that a guest published anything. The real lifecycle
is exercised by `publication-root/tests/real_wasm_chain.py` with the compiled
kernel, the produced root WASM, the real provider and real nginx.

## Configuration and deploy integration

- Discovery is `GET <base>/syscalls_list` with ordered typed function metadata.
  Both operations accept one i32 and return one i32, encoded as the seven-byte
  version-1 frame `[1, 1, 0x32, u32-le]`. Startup fails closed if either
  imported name or signature is unavailable.
- The mailbox remains the private user root's `publication-requests/` directory;
  the target ABI addresses it as `user/publication-requests/`. The provider mounts it read-only;
  nginx never mounts it and the publication instance uses a separate user root. A publication request whose path names
  either qualified private root (`operator/...` or `user/...`) is rejected by the root before any
  ticket is written, so the mailbox cannot be mirrored into the nginx root under a qualified name.
- Directory semantics are fail-closed: a missing source directory yields `INVALID_SOURCE` (3) and
  no public node; publish creates only missing nginx ancestors; an existing non-symlink node or
  symlink at a destination name is a `DEST_CONFLICT` (4) and is left untouched; unpublish of an
  absent path is idempotent (0). The mailbox directory is ensured with create-if-absent semantics,
  so a missing or already present directory both work while an obstructing non-directory fails
  before the provider import.
- Provider roots are disjoint: `PATH_TO_SKRYNIA_DISK` holds source bytes,
  `PATH_TO_NGINX_SKRYNIA_ROOT` holds only publication symlinks. The full
  relative path is mirrored, e.g. `apps/x/releases/<id>/a.js` becomes
  `<nginx-root>/apps/x/releases/<id>/a.js`.
- skrynia-apps nginx configs keep `disable_symlinks on` globally and enable it
  only in publication locations. No private storage is directly servable.
- A stable public entry (for example `active.json`) is published once as a
  symlink to an immutable source target. A-B-A version switching and rollback
  rewrite only that private pointer atomically: the public symlink is retained,
  both immutable releases remain available and no unpublish/republish gap is
  introduced. A named published asset is revoked before its backing bytes are
  deleted or repurposed; an immutable-pointer switch is not such a revocation.
  The CAS A-B-A switch is covered by the real-chain fixture.
