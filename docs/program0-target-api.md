# Program 0 API — implemented candidate design

The owner requirements are in [program dispatch](intent-records/program-dispatch.md).
This describes the candidate userland protocol, not a kernel ABI change.
The implementation is in program0/ and program-management/; production
deployment and final qualification remain separate.

## Public invocation

Program 0 exposes one operation: invoke. The request format is a
32-byte cryptographically random target program ID followed by opaque
payload bytes to end of input. No operation byte, global token, caller
identity or transport-specific field is needed. The invoked program
produces the response bytes. IDs are opaque names, not credentials.

The precise ID width, status/error representation and resource handling
are design choices. Reject malformed or unknown IDs and never route to
an unrelated executable.

## Separate management program

The operator bootstraps a management program that follows the common
program repository protocol. It is invoked through the same public
interface as other programs. Its own protocol restricts management
operations to trusted users.

Implemented management operations, not Program 0 request opcodes:

- create(code) -> newly generated program ID;
- modify(id, code) -> success or error;
- delete(id) -> success or error.

Program 0 specifies the disk repository layout, shared RAM cache layout
and synchronization rules. The management program uses these rules and
ordinary machine operations to perform mutations. No privileged program
ID, registry-specific access check or management opcode is required in
Program 0 or the kernel.

Installed code is trusted to follow the protocol, including when it has
unrestricted access to RAM or disk. The management program must restrict
installation and mutations to trusted users. Other programs define their
own caller-facing authority; they must not inadvertently expose unsafe
operations. Program IDs are not credentials. The bootstrap and the
management program's own authentication policy are open design choices.

This is not isolation against malicious installed code: a program with
unrestricted machine access can deliberately bypass the shared protocol.
The design relies on trusted installed software and on each program
correctly controlling the operations it exposes.

Use cryptographically secure randomness and collision-safe durable
publication. Never intentionally reuse a deleted ID or silently replay a
mutation after an uncertain outcome. An interrupted create may leave an
unreachable program. Modification atomically publishes a complete new executable snapshot at
the same ID. These are implementation choices, not additional owner intent.

## RAM cache

Use shared RAM for cached executable bytes, indexed by ID; private WASM
memory is per invocation and cannot be the persistent cache. On a miss,
load the current durable executable and publish the cache entry only
after initialization. On a hit, copy a valid cached snapshot into the
evaluator's private linear memory for eval. RAM entries are disposable:
restart, eviction or cache loss must not lose durable programs. Cache-entry
allocation failures fall back to disk; failure to initialize the shared
request metadata can reject an invocation without mutating durable code.
Eviction changes no semantics.

Program 0 and the management program need a coherent registry/cache
protocol: the implemented single-entry cache uses the cooperative shared lease and
invalidation protocol defined in [program-repository-protocol.md](program-repository-protocol.md). A completed mutation must
prevent later invocations from observing stale or deleted code. A late
cache fill must not resurrect old code. Already admitted invocations may
finish using their selected snapshot. Eviction must
not corrupt a concurrent copy. All cooperating writers must follow the
same protocol. Cache sizing, synchronization and replacement are
implementation choices. The existing byte CAS, RAM and disk primitives
suffice; no new kernel primitive is required.

## Tests

Invoke multiple distinct guests by ID, verify opaque input/output,
restart with empty RAM, exercise hits/misses and mutation invalidation,
race fill/modify/delete and invoke/delete, reject unauthorized management
requests, test malformed IDs and collisions, and verify that independently
implemented cooperating programs use the same storage/cache protocol.
Do not claim isolation from malicious code with unrestricted RAM/disk
access. The management program is invocable without ID secrecy, but
invocation alone never authorizes a management mutation.
Program 0 must never parse transport metadata or authentication tokens.
