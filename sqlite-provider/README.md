# SQLite transaction FFI

Generic optional database capability, not part of the Skrynia kernel and not
a grant endpoint. Trusted ordinary WASM programs construct parameterized SQL
batches. The operator selects one private database path; the guest cannot
select another file, attach databases, load extensions or control transaction
lifetime. This is not a new isolation boundary between installed programs:
only install programs trusted with this configured database.

With feature `kernel-ffi`, add `sql_batch(Database::initialize(path)?)` to
the operator's complete `Syscalls::optimized` set. No kernel source change.
The named signature is `llll -> l`: input pointer and byte length, output
pointer and capacity, result byte length, all in ordinary caller memory.
Both memory ranges are validated before any effect. The wasm32 library
exports a safe `transact` wrapper.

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

Qualification: `cargo test --locked --features kernel-ffi`; real pinned ABI
3.3 kernel executing a WASM caller, including invalid memory range before
mutation, concurrent writes, a read during an uncommitted writer, rollback
on CAS or output bounds, and SQL transaction confinement. The guest library
also checks for wasm32-unknown-unknown.
