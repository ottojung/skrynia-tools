# SQLite transaction FFI

Generic optional database capability, not part of the Skrynia kernel and not
a grant endpoint. Trusted ordinary WASM programs construct parameterized SQL
batches. The operator selects one private database path; the guest cannot
select another file, attach databases, load extensions or control transaction
lifetime. This is not a new isolation boundary between installed programs:
only install programs trusted with this configured database.

Production uses the `remote-ffi` router in a separate provider process.
The generic kernel and provider share one private tmpfs directory. Discovery
pins the live RAM inode; restart the provider together with the kernel.
The named signature remains `llll -> l`: shared slot base, generation,
input length, output capacity, returning result length. The slot holds a
state byte, eight generation bytes, input bytes, and output space.
Both ranges are validated before any effect. The guest uses reusable
scratch allocations in the Program 0 arena and an embedded eval trampoline
to release or abandon the slot even when the FFI call traps. An abandoned
active slot cannot be reused until the provider completes it. No automatic
replay is performed. The `kernel-ffi` native adapter uses the same buffer
contract for equivalence tests.

Each call owns a connection and exactly one read or write transaction. WAL
permits concurrent snapshot readers, including during a writer. Write
transactions use BEGIN IMMEDIATE: SQLite serializes the short database write
transactions, not entire application requests. Clones of one native database
handle queue local writes before entering SQLite; readers bypass this queue.
Independent processes still rely on SQLite WAL locking and busy handling. No transaction handle or lock
survives a successful FFI call or a guest trap. Large objects should be staged
and streamed outside SQL transactions; this provider is for bounded metadata
batches, not 10 GB payloads.

The transient request is JSON `Batch { mode, statements }` with typed
parameters. Each statement may assert an exact row count or affected-row
count. A failed assertion, invalid statement or insufficient response buffer
rolls the entire transaction back. The response is `Reply::Committed` or a
definitive `Reply::Rejected` with failing statement index. Provider failures
or lost acknowledgements remain unknown outcomes, never automatic replays.
An initial busy transaction admission is a definitive rejection. Persistent
data lives in SQLite, not JSON snapshots.

The operator must provision a private directory and normal filesystem
durability. Combining this optional native provider with publication FFI,
the grant-specific schema/adapter, and release/migration are separate work;
this crate alone does not change the deployed grant protocol.

Qualification: `cargo test --locked --features remote-ffi`; real pinned ABI
3.3 kernel executing a WASM caller, including invalid memory range before
mutation, concurrent writes, a read during an uncommitted writer, rollback
on CAS or output bounds, and SQL transaction confinement. The guest library
also checks for wasm32-unknown-unknown.

## Atomic publication composition

The optional native `publication-ffi` feature provides `sql_publication`.
Configure it with the same database and a single confined publication
`State` (whose disk root is the private version directory). A trusted guest
supplies a read-only authorization batch, destination, and optionally the
index of a result containing exactly one relative source path. The provider
holds the publication lock from the authorization snapshot through the
hard-link rename or unlink. Unrelated database reads and writes are not
serialized by this lock; a retired source racing reclamation can fail
definitively rather than link the wrong version.

Publication consumes no object bytes and requires no temporary request
mailbox file. A nonzero filesystem refusal is returned as a rejected
operation; an uncertain filesystem outcome traps. Never automatically
retry an unknown outcome. Do not run another publisher for the same public
root unless it shares the same serialization boundary.
