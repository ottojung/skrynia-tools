# Concurrent grant guest (not yet a production replacement)

This ordinary WASM module directly serves the existing framed grant API.
It has no global shared-RAM request lock and no snapshot journal. It uses
the metadata crate and named `sql_batch` and `sql_publication` FFI. GETs read one immutable
version using a single descriptor throughout verification and streaming.
Create and modify reserve a non-reused version name in SQLite, durably write
an exclusive file, and consume the reservation in their short metadata
transaction. Staging leases are renewed during streaming; expiration fences a
stalled upload from committing. A lost provider acknowledgement permits one
identical retry of a monotonic reservation/lease update, never allocation or
the object commit itself. A known rejected transaction permits cleanup
of its own version; a database/transport failure has an unknown outcome and
must leave its file alone. Delete and replacement retire old versions. GET
reselects metadata if reclamation removes a selected old name before open; an
already-open descriptor retains its inode throughout verification and streaming.

Build and exercise it against the real ABI 3.3 kernel:

```sh
cargo build --locked --release --target wasm32-unknown-unknown
SKRYNIA_DATABASE_GUEST_WASM="$PWD/target/wasm32-unknown-unknown/release/skrynia_grant_database_guest.wasm" cargo test --locked
```

See [database-host](../database-host/README.md) for the two-process remote FFI composition
and disposable HTTP/restart qualification.

The fixture creates a fresh SQLite database and private version directory,
issues credentials, and exercises concurrent reads, conflicting conditional
writes, independent uploads, and byte-exact retrieval. A production operator
must initialize the database and version directory outside the public API.

## Remaining release gates

The disposable HTTP and application acceptance fixtures use the generic
kernel and separate shared-RAM FFI provider, including integrated
reclamation and the notification worker. Production deployment and
production-sized transfers remain to be qualified. Upgrade the two
authorized production datasets using a separately reviewed one-time
operator migration. No compatibility reader belongs in this crate.

Do not deploy this candidate over an existing production service.
