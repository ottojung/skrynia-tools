# Program 0 API — proposed design, not yet approved

The owner requirements are in [program dispatch](intent-records/program-dispatch.md).
This is a candidate userland protocol, not a kernel ABI change. The deployed
implementation does not yet conform.

## Operations

A request begins with a one-byte operation code. Proposed ID representation:
32 raw cryptographically random bytes. IDs are public-safe opaque names, not
credentials. A program's code is immutable for its ID.

| Opcode | Request after opcode | Successful response |
| --- | --- | --- |
| 0 | WASM bytes to end of input | newly allocated ID |
| 1 | ID, then opaque payload to end of input | opaque program output |
| 2 | ID, then end of input | empty |

The concrete status envelope, error codes, and length/resource limits are
open choices. Reject truncated IDs, trailing deletion bytes, malformed code
where detectable, and collisions without overwriting existing programs.
Use the kernel randomness primitive, durable file publication and unique IDs.
An interrupted create may leave an unreachable program; never silently retry
a mutation after an uncertain outcome. A deleted ID is never intentionally reused.

## Lifetime and authority

Create persists immutable WASM under its ID. Invoke resolves the ID, obtains
the executable bytes and uses generic eval with the userland invoke callback.
Delete removes the durable entry and invalidates the cache. Concurrent
invocations already admitted may finish; subsequent invocations must fail.
Recreation allocates a fresh ID.

Open decision: if create/delete are exposed on the same unrestricted interface,
any caller can allocate disk and delete any known ID. This is the straightforward
consequence of no Program 0 authentication and non-secret IDs. Decide whether
this is intended or whether management is exposed only through a separately
controlled interface outside Program 0. Do not silently add a token or treat
IDs as secrets. The wire format must remain independent of HTTP and TLS.

## RAM cache

Use shared RAM for immutable program bytes, indexed by ID; private WASM
memory is per invocation and cannot be the persistent cache. On a miss load
disk bytes, publish a cache entry only after initialization is complete, and
copy to the evaluator's private linear memory for eval. On a hit use cached
bytes. RAM entries are disposable: restart, eviction, allocation failure,
or cache loss must not lose durable programs. Eviction changes no semantics.

Serialize cache publication and deletion for each ID; prevent a late fill
from resurrecting a deleted program. Pin a snapshot while copying it so
eviction/reuse cannot corrupt concurrent eval. Disk and cache are private to
the proxy's authority boundary; downstream guests must not mutate program
files or cache metadata. Bound cache memory and evict as needed. No new
kernel primitive is required; the existing byte CAS, RAM and disk operations
suffice. Do not choose a cache size or replacement algorithm as owner intent.

## Tests

Create two different guests, invoke both by ID, verify opaque input/output,
restart with empty RAM, exercise hits/misses, delete after caching, race
fill/delete and invoke/delete, test malformed IDs and non-reuse. The proxy
must never parse transport metadata, require a global token, or route every
request to a fixed guest. All application semantics stay in invoked programs.
