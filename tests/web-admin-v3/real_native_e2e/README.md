# Public program-ID native admin acceptance

Current tests exercise the actual compiled kernel, Program 0 and ordinary
native service. The HTTP request is exactly the 32-byte public program ID
followed by the service payload. No mandatory gateway or root bearer is used.

## Current fixture contract

The `Public program ID admin acceptance` workflow builds the exact pinned
kernel, dispatcher, service and ordinary echo guest. Each fixture checks
the SHA-256 of the bytes it consumes. Required artifact environment pairs:

| Artifact | Path | SHA-256 |
| --- | --- | --- |
| Kernel | `SKRYNIA_KERNEL_BIN` | `SKRYNIA_KERNEL_SHA256` |
| Program 0 | `SKRYNIA_P0_WASM` | `SKRYNIA_P0_SHA256` |
| Service | `SKRYNIA_P1_WASM` | `SKRYNIA_P1_SHA256` |
| Echo child | `SKRYNIA_ECHO_GUEST` | `SKRYNIA_ECHO_SHA256` |

The service is provisioned under a fresh public ID in a disposable user
repository. Ordinary-service operator/admin capabilities are generated for
the fixture and remain independent of the routing ID. Browser sessions use
the program ID plus scoped service capabilities. The reverse proxy forwards
the body unchanged; it injects no credential.

- `run.mjs`: real HTTP, byte-exact guest invocation, CAS, unknown/truncated
  IDs, denied mutation of the original read-capability namespace, liveness.
- `p1_admin_ops.mjs`: raw native version/history/admin operations.
- `p1_admin_adapter.mjs`: the shipped adapter's equivalent operations.
- `chromium.mjs`: real static admin UI over direct public-ID transport.
- `fixtures/restart_reconcile.mjs`: real lost response after commit, no blind
  mutation replay, explicit reconciliation and byte-identical restart.
- `fixtures/chromium_pagination_1000.mjs`: full 1000-version browser listing.
- `../p1_admin_scale_1000.mjs`: durable scale acceptance and uncertain reply.

The current workflow results, not old evidence files, determine which
candidate checks pass. No fixture changes production data or deploys.

## Historical evidence

`EVIDENCE*.json` and `ADMIN_OPS.md` describe the withdrawn global-token
gateway architecture. They are retained solely for historical provenance.
Their digests and results must not qualify current program-ID candidates.
See repository history for the previous version of this README.
