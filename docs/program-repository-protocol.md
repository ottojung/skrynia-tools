# Program repository protocol (userland)

Intent: `docs/intent-records/program-dispatch.md` (Program 0 is a
transport-agnostic program-ID execution proxy). This document defines the
common userland protocol for where program bytes live on disk and how they are
cached in shared RAM. It is a cooperative registry, not an access-control
boundary; installed programs are trusted software.

## Invocation framing

Public Program 0 accepts exactly one stream:

```text
[32-byte program ID][payload ...]
```

The ID is opaque and cryptographically random. Program 0 imposes no secrecy
requirement on it and makes no assumption about the transport (HTTPS, plain
HTTP, or another transport). Program 0 reads exactly 32 bytes, then evaluates
the selected program with the caller's input (positioned at the payload) and
output handles. A truncated or malformed ID fails closed before any evaluation.
There is no Program 0 token, authentication scheme, or mandatory gateway.

Program creation, modification and deletion are a separate management
program's responsibility. Management authorization is not a Program 0
protocol and is out of scope here.

## Disk layout

```text
user/p0-programs/<64 lowercase hex chars>.wasm
```

- The file name is the lowercase hex encoding of the 32 ID bytes, followed by
  `.wasm` (64 hex + 5 = 69 bytes).
- Disk is the persistent source of truth. Program bytes are ordinary files.
- ID-derived filename characters contain only `[0-9a-f.]`, so the encoding is injective and cannot
  escape the directory.
- Management writes a complete new file and uses the invalidation protocol
  below; Program 0 only reads.

## Shared RAM layout (ABI 3.2 arena)

Absolute byte offsets in the kernel-provided shared RAM object:

| Offset | Size | Meaning |
|---|---|---|
| 0 | 1 | grant service application lock byte (application-owned) |
| 1..64 | 63 | reserved |
| 64..80 | 16 | per-request owner tags (existing) |
| 80 | 1 | global shared CAS lease byte (existing) |
| 81..113 | 32 | cached program ID |
| 113..117 | 4 | cached code length, little-endian u32 |
| 117 | 1 | cache state: `0` invalid, `1` valid |
| 118..128 | 10 | reserved, zero |
| 128..2_096_128 | 2_096_000 | cached code bytes (bounded) |

The lease byte keeps its existing semantics: `0` free, `1..=16` owner tag.
Management holds the same byte with writer tag `17` (`MGMT_TAG`), which
never collides with a Program 0 owner tag.

## Application lock byte

Byte 0 is reserved for the grant service application lock and is the only
application-specific byte in the shared layout. Program 0 never reads or
writes it, and the registry cache protocol never uses it. Claiming,
observing and releasing it is entirely application userland: a thin
application-owned supervisor claims the byte, evaluates an internal worker
with the transport descriptors, releases the byte on every outcome
(including a negative `eval` result from a trapped worker) and returns the
worker's result. A direct CAS lock held across fallible logic can otherwise
remain held after a trap; the supervisor converts traps into return values
so recovery never depends on Program 0 cleanup. Do not reuse the registry
lease byte at 80 or the cache slots for application locking.
The cache is one bounded entry. Programs beyond the current executable size
limit are rejected. Program 0 ensures a region of at least 2_096_128 bytes. The kernel's
relative seek and truncate operations are not an atomic grow-only primitive.
During instance startup, complete one invocation (including a rejected
unknown-ID request) before allowing concurrent invocations of programs that
resize RAM beyond this region. A cooperating program must preserve the
reserved prefix and must not truncate it while the dispatcher is active.
After initialization, a Program 0 request checks for the existing capacity
and does not truncate a larger RAM object. This is a cooperative protocol
obligation, not a kernel-enforced restriction on trusted programs.

## Cache protocol (Program 0, reader)

1. Try CAS byte 80 from `0` to the request's owner tag.
2. If the lease is not acquired, skip the cache entirely and read disk.
3. Under the lease: if state is valid, ID matches, and length is in
   `1..=MAX_CODE`, copy the code to private memory.
4. Otherwise read disk, and if the code fits the bound, refill:
   invalidate (state := 0), write ID, length, code, then state := 1 last.
5. Release the lease **before** evaluating the program. The lease is never
   held across `eval`.

A crash or failed I/O mid-refill leaves the state invalid (or the previous
untouched entry), so a half-written entry is never treated as valid. Cache
read/allocation errors fall back to disk, and a failed advisory cache fill
does not prevent execution of a successfully loaded durable snapshot.
An error in synchronization metadata initialization, acquisition or release
remains a request failure; cache entry I/O errors are advisory. If a crashed request left the lease owned, the cache is bypassed
(disk fallback) until the owner or a quiescing operator clears it; correctness
never depends on the lease.

## Management invalidation (writer)

The installed management artifact is a supervisor plus an embedded
mutation worker (one registered program; see the management README for
the build order). The supervisor verifies the credential, claims the
lease, evaluates the worker, and releases on every eval outcome, so a
trapped worker cannot leave the lease held. Before replacing or deleting
a program file, management must:

1. Acquire the lease (CAS byte 80 from `0` to writer tag `17`).
2. Set the cache state byte to `0`.
3. Atomically publish or delete the disk file, syncing the parent directory.
4. Release the lease only after the mutation completes or fails.

Invalidation and durable mutation are one lease interval. A cache miss holds
the lease continuously through disk read and cache fill, so a stale snapshot
cannot be published after invalidation. Contended readers use atomic disk
snapshots without filling the cache. Management must publish via same-directory
rename, never in-place writes. A Program 0 reader lease never spans
evaluation; only the ordinary management supervisor holds its writer lease
across its own supervised mutation worker evaluation.

## Bounds and errors

- Program code: at most 2_096_000 bytes; one extra byte fails closed.
- Shared RAM cache writes are bounded by the fixed region above.
- Program 0 error codes: malformed/truncated ID `-4`; kernel/read errors are
  propagated fail-closed. Evaluation status is returned as before: zero is
  success, a negative status is failure (traps included), and a positive
  result is invalid.

There is no callback gateway. Every evaluated program imports the same fixed
`skrynia_v3_2` kernel imports and configured `syscall` FFI as the root, with
entrypoint `skrynia_main(input_fd, output_fd) -> i32` against its own private
memory. The pure Rust `skrynia-program-repository` crate exports the common
path encoding, size bounds and absolute layout constants; independent
programs may implement the documented protocol without this crate. Shared
direct guest helpers live in `skrynia-native-service`; see
[direct SDK](direct-sdk.md).
