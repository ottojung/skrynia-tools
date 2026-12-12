# Publication path inventory

Integration path inventory, not a release approval. The explicit
`operator/` and `user/` prefixes select existing private ABI roots. They
do not require moving their persisted contents.

| Path / surface | Root | Kind | Publication status |
|---|---|---|---|
| `operator/security/publication-root.sha256` | private publication operator disk | publication credential verifier | never published; read only by the separate publication root |
| `user/p0-programs/<id>.wasm` | ordinary dispatcher user disk | executable repository | private; shared by dispatcher and management, not public static assets |
| `user/security/program-management.sha256` | dispatcher user disk | management verifier | private; independent management authority |
| `user/programs/operator.cap` | private user disk | test operator capability | private |
| `user/publication-requests/<8 hex>` | private root-writable user disk | request-only mailbox | create-only u32 ticket, bounded UTF-8 relative path, read-only to provider, removed by the root after the import |
| `user/programs/active/<id>.bin` | private user disk | mutable code pointer | private, never published |
| `user/programs/blob/<hash>.bin` | private user disk | immutable sealed code | private |
| `user/programs/ready/<id>/<hash>.ready` | private user disk | ready marker | private |
| `user/programs/appdata/<cap>/<hash>.bin` | private user disk | application data | private, never published |
| `user/grant-service/publication-requests/<8 hex>` | shared grants user disk | request-only mailbox | private; used by the shared grant program instead of the standalone root mailbox |
| `apps/<app>/...` | separate nginx root | example releases, stable assets, active pointer | explicit hard links; never a static alias to storage |
| `operator/...`, `user/...` | qualified private roots | operator/security, user mailbox, user programs/data | never publishable; the root rejects both qualified tokens before writing a ticket or invoking the provider |

## Actual WASM publication lifecycle

`skrynia-publication-root` is a separate root WASM built from this repository.
It imports `syscall.publish`/`syscall.unpublish` directly, authenticates the
publication credential, validates generic path grammar and private-root exclusion,
writes the mailbox, invokes the import synchronously and returns the outcome.
For the standalone program, configure its private kernel instance. A
kernel hosting the shared grant program can also configure the privately
bound provider; grant callers are authorized by that program per explicit
publication request, not by direct access to the provider. The kernel does
not distinguish roots from evaluated programs when resolving configured
imports. See the [standalone outcome contract](../publication-root/README.md).

A direct HTTP call to the provider checks only the provider, not the root's
WASM lifecycle. The full lifecycle is exercised by `publication-root/tests/real_wasm_chain.py` with the compiled
kernel, the produced root WASM, the real provider and real nginx.

## Configuration and deploy integration

- Discovery is `GET <base>/syscalls_list` with ordered typed function metadata.
  Both operations accept one i32 and return one i32, encoded as the seven-byte
  version-1 frame `[1, 1, 0x32, u32-le]`. Startup fails closed if either
  imported name or signature is unavailable.
- The standalone root uses `user/publication-requests/`; the shared grant
  program uses `user/grant-service/publication-requests/`. Select the
  matching directory for `PATH_TO_PUBLICATION_REQUESTS`, readable only by
  trusted participants and read-only to the provider. Mailbox writers may
  create a missing directory; a non-directory causes a failure before the
  provider call. The standalone root rejects qualified private paths before
  it writes any ticket.
- Set `PATH_TO_SKRYNIA_DISK` to the source and
  `PATH_TO_PUBLICATION_STAGE` to a non-served staging directory; set
  `PATH_TO_NGINX_SKRYNIA_ROOT` to the provider-owned public subtree. These
  three disjoint directories share one provider-visible mount and must not
  overlap the mailbox. A relative source file such as
  `apps/x/releases/<id>/a.js` is explicitly hard-linked at
  `<public>/apps/x/releases/<id>/a.js`.
- A missing source or ancestor yields `INVALID_SOURCE` (3). A directory,
  symlink or special file at the final public name is `DEST_CONFLICT` (4).
  Publishing replaces a regular public entry atomically. Unpublish is
  idempotent for an absent key, even with no backing source path.
- Mount only the public subtree read-only in nginx, with symlink following
  disabled. ABI roots, the source, mailbox and stage are never static roots.
- When switching or rolling back `active.json`, replace the private entry
  with a fresh inode and explicitly publish it again. nginx serves the
  previous inode until the publish succeeds. Do not mutate published bytes
  in place. Unpublish when revoking a public link; deleting a private name
  is not revocation.
