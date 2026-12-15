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

## Shared RAM layout (ABI 3.3 arena)

Absolute byte offsets in the kernel-provided shared RAM object:

| Offset | Size | Meaning |
|---|---|---|
| 0 | 1 | grant service application lock byte (application-owned) |
| 1..64 | 63 | reserved |
| 64..80 | 16 | per-request owner tags (existing) |
| 80 | 1 | global shared CAS lease byte (existing) |
| 81..88 | 7 | reserved |
| 88..105 | 17 | next arena allocation offset |
| 105..122 | 17 | scratch allocation list head (two-bank address) |
| 122..128 | 6 | reserved |
| 128..4_480 | 4_352 | 256 bucket heads; first byte of program ID selects the bucket |
| 4_480 and above | dynamic | cache entries and reusable FFI scratch allocations |

Program 0 and the management supervisor/worker must use the same layout.
When replacing these artifacts, stop the instance and install matching
builds together. Shared RAM then starts empty; executable files and
public program IDs do not need migration.

The lease byte keeps its existing semantics: `0` free, `1..=16` owner tag.
Management holds the same byte with writer tag `17` (`MGMT_TAG`), which
never collides with a Program 0 owner tag. Scratch allocation uses tag 18
only while manipulating arena metadata, never during an FFI call.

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
Program 0 ensures the fixed 4,480-byte prefix with
`truncate(ram_fd, 4_480, -1)`. It grows the arena using the same minimum-only
operation when inserting an entry. The prefix starts zeroed. There is no
startup scan, warmup request, or startup gate. A cooperating program must
preserve the prefix and arena and must not truncate shared RAM through them;
the kernel does not enforce this userland layout.

Each 17-byte address has one active-bank byte (0 or 1), followed by two
little-endian u64 offsets. Zero means an empty bucket or not-yet-used arena.
Write the alternate bank completely before switching the active byte. Each
bucket is a chain of entries, with older offsets below newer ones. Each entry
has a 56-byte header: validity byte at +0 (0 empty, 1 valid), next offset
at +8 (u64), allocation capacity at +16 (u32), code length at +20 (u32),
ID at +24 (32 bytes), with code starting at +56. The node's link and capacity
stay fixed throughout reuse. The maximum executable size is unchanged.

## Cache protocol (Program 0, reader)

1. Try CAS byte 80 from `0` to the request's owner tag. On contention, use
   the durable file directly without reading or filling the cache.
2. Under the lease, look in the ID's bucket for a live matching entry and
   copy the code to private memory. A normal hit makes no file lookup.
3. If absent, read the durable file and attempt to fill that entry. The first
   successful call after a restart may read disk; loading another ID never
   displaces an existing entry. Reuse an invalid allocation in the same
   bucket if it fits, or grow the arena. Mark a reused node live only after
   writing the full code. Link a new node only after completing its contents
   and publishing its reserved extent.
4. Release the lease **before** evaluating the program. The lease is never
   held across `eval`.

Cache reads and fills are advisory on I/O failure. A partial write cannot
make a not-yet-complete entry live or replace a selected address bank.
Other IDs’ cached code remains untouched. Deletion and
replacement make the old allocation reusable; the arena does not shrink
and active entries are not evicted. A persistent failure in lease
initialization, acquisition or release is a request failure. If an owner
leaves the lease taken, later invocations bypass the cache until the lease
is recovered; correctness does not depend on hitting the cache.

## FFI scratch allocations

A scratch block is allocated under the arena lease and linked through the
scratch list. Its immutable header is next offset and capacity (two
little-endian u64 values), followed by a CAS state byte, a little-endian u64
generation and payload. Reuse increments the generation. A provider claims
only a READY slot with the matching generation and checks the generation
again after CAS. Completion permits reuse; an abandoned active call retains
its allocation until the provider finishes. A stale request cannot execute
using a reused slot. The allocator and code cache share the same bump
pointer; neither may truncate the arena. This is a trusted userland
convention, not a kernel authority boundary.

## Management invalidation (writer)

The installed management artifact is a supervisor plus an embedded
mutation worker (one registered program; see the management README for
the build order). The supervisor verifies the credential, claims the
lease, evaluates the worker, and releases on every eval outcome, so a
trapped worker cannot leave the lease held. Before replacing or deleting
a program file, management must:

1. Acquire the lease (CAS byte 80 from `0` to writer tag `17`).
2. If that exact ID is cached, set its entry validity byte to `0`.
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
- The prefix is fixed; cached code allocations grow on demand, subject to available shared RAM.
- Program 0 error codes: malformed/truncated ID `-4`; kernel/read errors are
  propagated fail-closed. Evaluation status is returned as before: zero is
  success, a negative status is failure (traps included), and a positive
  result is invalid.

There is no callback gateway. Every evaluated program imports the same fixed
`skrynia_v3_3` kernel imports and configured `syscall` FFI as the root, with
entrypoint `skrynia_main(input_fd, output_fd) -> i32` against its own private
memory. The pure Rust `skrynia-program-repository` crate exports the common
path encoding, size bounds and absolute layout constants; independent
programs may implement the documented protocol without this crate. Shared
direct guest helpers live in `skrynia-native-service`; see
[direct SDK](direct-sdk.md).
