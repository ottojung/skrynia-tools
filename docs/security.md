# Security and failure boundaries

The kernel supplies generic execution and resource operations. Ordinary
programs own their caller-facing authority. The repository/cache protocol
relies on trusted installed software, not isolation between such programs.

## Credentials

- Public routing IDs are cryptographically random names, not credentials.
  Program 0 does not authenticate and cannot infer any transport properties.
- The separate ordinary management program authenticates its own private
  management credential before mutating the shared repository. Trusted
  installed programs can access user RAM/disk; do not give arbitrary clients
  an unrestricted machine-operation interface.
- The separate publication root uses its own private publication credential.
  It is not a Program 0 credential and must never appear in browser code,
  URLs or logs.
- The ordinary service addresses data by a 32-byte read capability; the
  corresponding write capability hashes to it. The read capability does not
  confer write authority. A write capability authorizes the namespace, not
  just one key. An app that needs per-object write isolation must use separate
  capability namespaces or an independently enforced mediated guest.
- Program registration and administration require separate authority.
  A public invocation identifier is not an administrator capability.
- The grant web admin keeps grant credentials only in session form fields and
  never persists them. The separate program-management page likewise keeps its
  management credential per operation. Protect the served code and origin
  accordingly; a browser credential is not a substitute for service
  authorization.

## Mutation outcomes

A valid success frame confirms the specific operation; an explicit conflict
does not. HTTP transport success alone proves neither. A client must require
a complete versioned response frame and, for writes, the expected content
digest. Unexpected status, malformed responses and lost replies can leave the
outcome unknown. Reconcile using authoritative reads, operation IDs or revision
history rather than automatically replaying writes.

Untrusted holders of a namespace write capability can overwrite or delete
objects even if their intended client protocol only creates entries. Thus
append-only and immutable claims require cooperating writers or an independent
service that enforces those restrictions. Digest verification detects
corruption but cannot restore lost data.

## Publication boundary

ABI-created files are private storage, not a static website root. A
standalone publication root uses `syscall.publish` and `syscall.unpublish`
under its own credential on a private kernel instance. A shared-grant
kernel can configure the privately bound provider too; the grant program
authorizes an explicit operation for a scoped caller instead of exposing a
generic publication credential. Public HTTP clients must not reach the
provider or its shared RAM directly. A grant request that only reads or writes
storage does not make that storage public on the static host.

Every evaluated program can resolve its instance's configured imports;
the kernel does not enforce root-only publication. Install only trusted
programs and expose only their caller-facing interfaces. The private
provider and shared RAM must never be exposed to untrusted callers.

The standalone publication root authenticates against
`operator/security/publication-root.sha256` and rejects malformed or
private paths before allocating a shared slot. The common grants WASM
uses its scoped authority and transactional metadata. Both use the
[shared RAM FFI protocol](../ram-ffi/README.md), including generation
fencing, one atomic slot-state byte and an eval trap boundary. A delayed
provider call cannot act on a newer reuse of the same slot. A provider
whose kernel owner is gone cannot access a replacement RAM instance.
Unknown outcomes are not automatically replayed.

A public entry is a hard link to an explicitly published regular inode.
Private inode bytes must not change in place. Replacing the private name
cannot alter a prior public version; revoke to remove it and publish to
switch to a new inode. A stable release pointer uses explicit atomic
republish after its private update; both immutable releases can remain
retained without a public-name gap. An unknown publication outcome must be
reconciled with the public key before repeating the action.

## Transport and isolation

Use HTTPS except explicit disposable loopback tests. Do not put capability
values in endpoint URLs, diagnostics, source bundles or repository history.
Clients validate endpoints, reject redirects where the protocol requires it,
and bound response frames. Browser origin policy still applies.

Static application origins are distinct from the admin origin and each other.
An optional ordinary HTTP reverse proxy forwards binary bodies unchanged.
No shared credential is injected. Ordinary program interfaces must enforce
their own authority; every evaluated program receives the same configured
FFI as the root, with installation trust as the boundary. Test these
boundaries against compiled guests.

Publication requires explicit authorization in the trusted program. nginx
mounts only the provider-owned public subtree, read-only, with symlink
following disabled. Never mount ABI roots, the source tree, shared RAM or
private staging in nginx. The provider writes only its staging and public
roots and does not modify source file contents.

## Release and recovery

Build the exact source revision in an appropriately constrained environment.
Immutable code identity protects code rollback. The ordinary native service
uses a monotonic active revision; the grant static-release pointer
(`active.json`) instead uses an `ifSha256` byte CAS with no monotonic revision,
so it rejects stale writes against the observed bytes but makes no A-B-A
replay claim. A code rollback does not roll back data.
Separate static asset verification, backup, import, authorization and recovery
plans are required before production promotion.

Web Push is a coalesced invalidation mechanism. Delivery and acknowledgement may
repeat after failures; readers consult authoritative data. The provider's sender worker needs bounded outbound networking, TLS
validation, scoped subscription access and a durable database outbox.
The delivery library performs one encrypted wake-up; the database owns
selection, retry and acknowledgement.

Local model tests, fixture tests and pinned disposable integration tests
are distinct evidence; none alone establishes production readiness.
