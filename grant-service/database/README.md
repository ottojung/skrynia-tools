# Transactional grant metadata (candidate)

This is the database-backed implementation of the existing grant model, not
a new client protocol. The ordinary WASM grant program constructs bounded
parameterized transactions; the generic Tools SQLite provider executes
them. Grant policy does not move into the kernel or the provider.

- Object lookup uses the indexed logical key. Immutable version identifiers
  select private files. No object bytes are stored in the database.
- A write transaction checks authority, scope, preconditions, directory
  conflicts and quota, and changes the object row, scope counters and
  notification outbox atomically. Ancestor relationships and unique
  credentials are indexed. Quota counters include all matching objects
  regardless of which grant created them.
- SQLite WAL supports concurrent readers, including during a write.
  SQLite admits one writer transaction at a time; no request-level
  lock is needed. Uploading, hashing, syncing and sending file bytes
  happen outside SQL transactions.
- Version names are allocated once in the database and never reused. Upload
  reservations fence abandoned writers; retirement is durable until the file
  is unlinked and its directory synced.
- Notifications use indexed subscriptions and an outbox; acknowledgements
  are conditional on the subscription identity and pending generation.
- Publications are rows too, and a version file is kept while it is current or
  public. Links not yet known to match their row are listed separately.
- Triggers record which replicated rows changed, one record per row; see
  [replication](../replication/README.md).
- The persistent format is typed relational data, not a JSON snapshot.
  JSON remains the existing network framing and the generic SQL batch wire
  representation; neither is an on-disk state file.

The schema is initialized only in a fresh database. This code does not
automatically migrate existing deployments. The provider is an
operator-configured trusted capability, not an endpoint offered to clients.

## Qualification

Run `cargo test --locked` here. Differential tests compare authority and
usage with the prior in-memory model. Concurrent quota and CAS tests check
the actual transaction outcomes. Push tests exercise the atomic outbox,
subscription updates and stale delivery receipts.

See ../database-guest/README.md for the real kernel integration test and
remaining production work.

## Local version collector

The FFI provider runs the collector internally, sharing the configured
SQLite handle and private version directory. Do not launch a separate
collector against a live provider.

Each tick expires at most one batch of staged reservations, removes one
batch of retired files, and checks one batch of directory entries for late
orphans. It resumes its directory iterator across ticks. Unlink and directory
sync precede retirement acknowledgement. An already-open reader retains
its inode; a reader that loses the open race reselects the current version.
A stalled uploader cannot commit after its staging row is expired.

Use a consistent database and version directory from the same installation;
never run two independently writable copies of one database against a
shared version directory. Back up and restore them as one stopped state.

## Staging admission

The database tracks active reservations and abandoned stages awaiting durable
unlink. The default aggregate byte budget is 20,000,000,000 and the default
number of admitted stages is 1024. A guest charges ahead of every write, in
4 MiB blocks (falling back to the exact needed bytes near the limit). A
short transaction rejects admission as `busy` without reserving additional
bytes. Commit consumes the reservation in the object transaction; rollback
keeps it. Abandoned stages keep their charge until the collector confirms
unlink and directory sync. No transaction spans upload I/O.

This is a logical staging budget, not a filesystem quota: committed files,
public hard links, and unlinked inodes still open by a stalled invocation
are not included. Provision filesystem headroom separately. A new host's
offline initialization accepts `SKRYNIA_MAX_STAGING_BYTES` and
`SKRYNIA_MAX_STAGING_UPLOADS`; values are persisted in SQLite.
