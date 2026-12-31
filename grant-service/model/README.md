# Shared grant semantic core

This is a pure Rust model of the pinned historical normative grant contract,
not an HTTP service or a WASM executable by itself. It uses the specified
hierarchical object keyspace, independent operations, issuer/user credentials,
delegation, quota accounting and byte-content CAS. The ordinary WASM adapter
must serialize each transaction and durably commit actual object bytes and
metadata together, including subscription changes. The adapter must call
startup only on service startup, never recreate a revoked root on an
arbitrary request, and keep the root issuer credential private.

No account entity, client-specific authority, or admin-only operation.
The internal subscription hooks are not external operations; a push adapter
must authenticate its own specified capabilities and commit its outbox in the
same transaction.

Child limits are positive safe integers. A grant may start over its own
budget; its creation is charged to ancestors. Subsequent charged operations
must fit the acting grant and ancestor budgets. Inspection, listing and
deletion require no quota headroom.

Host tests exercise the pure semantics only. They do not establish compiled
WASM, persistence or production readiness.
