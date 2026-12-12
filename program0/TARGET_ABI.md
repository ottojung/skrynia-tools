# Program 0 on the target ABI

Derivative design for owner-approved ABI 3.3. Program 0 is a
transport-agnostic program-ID dispatcher with no gateway, no authorization
and no application policy. No embedded kernel program, no production
deployment. Intent: `docs/intent-records/program-dispatch.md`; repository
protocol: `docs/program-repository-protocol.md`.

## Entry and boundaries

The kernel calls the root export `skrynia_main(input_fd, output_fd) -> i32`.
Fixed imports use `skrynia_v3_3`; u64 buffer pointers address the caller's
exported linear memory. The caller supplies `[32-byte program ID][payload]`.
P0 reads the opaque ID, loads `user/p0-programs/<64 lowercase hex>.wasm`
from disk (through the bounded shared-RAM cache) into its private memory
using bulk read, then calls one
`eval(code, size, input_fd, output_fd)` with the payload still unread on the
input handle. Code is snapshotted by the kernel before execution. There is
no token, no authentication scheme and no mandatory gateway. The evaluated
program imports the same fixed `skrynia_v3_3` imports and configured
`syscall` FFI as the root, with entrypoint
`skrynia_main(input_fd, output_fd) -> i32` against its own private memory.
No callback import, selector or indirect table exists.

## Dispatch order and recovery

1. Read the 32-byte ID; a truncated ID fails before any evaluation.
2. Open a private RAM view and call `truncate(fd, required, -1)` to ensure
   cache capacity atomically. A larger object is never shrunk, and the first
   concurrent requests need no warmup.
3. Claim one owner tag, then load under the registry lease (disk fallback
   on contention); a half-written cache refill never becomes valid.
4. Release the owner tag. The registry lease is already released inside the
   load; it is never held across `eval`.
5. Close the private RAM descriptor.
6. Evaluate the snapshot with the transport descriptors and return zero on
   success, the negative child status on failure (a positive status is
   invalid); then close the transport descriptors.

Program-ID parsing precedes owner acquisition. Every shared resource is
released BEFORE `eval`: P0 performs no post-eval cleanup and owns no
application lock, so a trapping child cannot orphan P0 resources and
application recovery lives entirely in application userland. The kernel
moves the descriptor table into the child and restores it on every outcome,
including traps; `eval` never closes descriptors implicitly.

## Per-request isolation

Shared RAM usage is the grant-service lock byte at offset 0 (never touched
by P0), the 16 one-byte owner tags at offsets 64–79, the registry lease at
offset 80, and the bounded program cache at offsets 81–2_096_128 (see
`docs/program-repository-protocol.md`). Paths, code and bulk descriptor
transfers use private buffers. Code loading checks EOF at the exact
2,096,000-byte limit, rejects one extra byte and closes the source on
every path. Nested eval is identical to top-level eval. Cooperating
programs respect the shared repository protocol and must not resize or
overwrite its reserved RAM.

## Explicit blockers and non-goals

- `copy` four-argument semantics remain owner-unresolved; no `copy` import
  or guessed signature is generated. Guests use bulk read/write loops.
- No P0 cleanup of application locks and no application-specific slots:
  a direct CAS lock held across fallible logic can remain held after a
  trap. Recovery is application userland (supervisor claims, worker runs,
  supervisor releases on all eval outcomes); see the application lock byte
  in the repository protocol.
- Old-ABI qualification evidence is historical and not acceptance of 3.3.
