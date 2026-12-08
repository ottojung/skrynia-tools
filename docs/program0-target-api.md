# Program 0 API — proposed design

The owner requirements are in [program dispatch](intent-records/program-dispatch.md).
This is a candidate userland protocol, not a kernel ABI change. The deployed
implementation does not yet conform.

## Public invocation

Program 0 exposes one operation: invoke. A proposed request format is a
32-byte cryptographically random target program ID followed by opaque
payload bytes to end of input. No operation byte, global token, caller
identity or transport-specific field is needed. The invoked program
produces the response bytes. IDs are opaque names, not credentials.

The precise ID width, status/error representation and resource handling
are design choices. Reject malformed or unknown IDs and never route to
an unrelated executable.

## Separate management program

The operator bootstraps a management program with sufficient authority
to change the persistent program registry. It is invoked through the
same public interface as other programs. Its own protocol controls
authorization for creating, replacing and deleting programs.

Proposed management operations, not Program 0 request opcodes:

- create(code) -> newly generated program ID;
- modify(id, code) -> success or error;
- delete(id) -> success or error.

Only the management program (and initial trusted operator provisioning)
may mutate the program repository and relevant registry metadata. Its ID
need not be secret. Public invocation does not grant management authority.
The management program must authorize mutations before performing them.
Ordinary guests must not acquire registry-write authority via the
callback or shared RAM access. The bootstrap, exact authorization policy,
and generic capability-delegation representation are open design choices.
No privileged program ID is recognized by the kernel.

Use cryptographically secure randomness and collision-safe durable
publication. Never intentionally reuse a deleted ID or silently replay a
mutation after an uncertain outcome. An interrupted create may leave an
unreachable program. Proposed modification semantics: atomically publish
a complete immutable executable snapshot for the same ID. Whether
modification retains an ID or allocates another ID remains open.

## RAM cache

Use shared RAM for cached executable bytes, indexed by ID; private WASM
memory is per invocation and cannot be the persistent cache. On a miss,
load the current durable executable and publish the cache entry only
after initialization. On a hit, copy a valid cached snapshot into the
evaluator's private linear memory for eval. RAM entries are disposable:
restart, eviction, allocation failure or cache loss must not lose durable
programs. Eviction changes no semantics.

Program 0 and the management program need a coherent registry/cache
protocol: proposed per-ID serialization and versioned immutable snapshots
(or a simpler shared invalidation generation). A completed mutation must
prevent later invocations from observing stale or deleted code. A late
cache fill must not resurrect old code. Already admitted invocations may
finish using their selected snapshot (proposed semantics). Eviction must
not corrupt a concurrent copy. Ordinary guests must not mutate registry
or cache metadata. Cache sizing, synchronization and replacement are
implementation choices. The existing byte CAS, RAM and disk primitives
suffice; no new kernel primitive is required.

## Tests

Invoke multiple distinct guests by ID, verify opaque input/output,
restart with empty RAM, exercise hits/misses and mutation invalidation,
race fill/modify/delete and invoke/delete, reject unauthorized management
mutations, prove ordinary guests cannot mutate the registry or cache,
test malformed IDs and collisions. The management program is invocable
without ID secrecy, but invocation alone never authorizes a mutation.
Program 0 must never parse transport metadata or authentication tokens.
