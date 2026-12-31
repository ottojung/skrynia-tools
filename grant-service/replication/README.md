# Replication and changing the leader

One host, the leader, serves the grant service. Any number of other hosts
hold copies, called replicas, and can take over. This crate copies the data
and records who leads. It runs inside the
[provider](../database-host/README.md), beside the kernel. Clients, the grant
protocol, Program 0 and the kernel are not affected.

This is manual mode: an operator decides every takeover. Automatic failover
is not implemented.

## What is copied

A checkpoint is one committed database state plus the object files it names.
The replicated tables are listed in `../database/src/schema/tracking/tables.rs`. Uploads in
progress, file cleanup, public links and roles belong to each host. Programs
and configuration are deployed to each host separately.

It uses ordinary files, hard links within one storage tree, and SQLite.
Hosts may use different filesystems.

**Every host holds the root token, all object bytes and the VAPID private
key.** Trust each one as much as the leader.

## How a copy works

Triggers give each changed row the next sequence number and keep one record
per row in `change_log`. A replica sends its position. The leader answers with
the current contents of every row changed after it. The replica fetches the
files it lacks, checks and syncs them, and then installs the rows and the new
position in one transaction. A failed copy changes nothing visible, and the
files it already fetched are used by the next one.

- Work and space follow the number of changed rows and the bytes of new
  files. Each row costs an index lookup. Nothing scans the database, the
  object directory or the public tree.
- Records that every configured host has are deleted. When the log exceeds
  its limit, the host furthest behind is dropped from it and later gets a
  full pass, which compares all rows but fetches only missing files.
- A new replica also needs a full pass. The leader logs each one.
- The leader keeps replaced files while a replica is fetching: for ten
  minutes after its last request, and at most six hours for one copy.
- After a takeover, each host follows from its own position. A former leader
  undoes only the rows it had changed alone.

Copying is asynchronous. **A takeover loses the changes that were not copied
yet, although clients were told that they succeeded. This includes
revocations: a token revoked just before a failure can work again.**

## Setup

Set these on every host. Without `SKRYNIA_REPLICATION_PEERS` the provider runs
alone, as before.

| Variable | Meaning |
| --- | --- |
| `SKRYNIA_REPLICATION_NAME` | This host's name |
| `SKRYNIA_REPLICATION_PEERS` | Every other host: `name=http://address:port,...` |
| `SKRYNIA_REPLICATION_BIND` | Address for the other hosts, such as `10.0.0.1:17381` |
| `SKRYNIA_REPLICATION_SECRET_FILE` | File with a shared secret of 32 or more characters |
| `SKRYNIA_REPLICATION_POLL_MS` | Pause between checks, default 1000 |
| `SKRYNIA_REPLICATION_LOG_PERCENT` | Log limit as a share of all replicated rows, default 25 |
| `SKRYNIA_REPLICATION_LOG_FLOOR` | Records always allowed, default 10000 |

The endpoint speaks plain HTTP. **Bind it only to an encrypted private
network**, such as WireGuard or an SSH tunnel. Never publish it.

To add a replica, prepare the same directories as for a new installation, but
create the database with `init-replica DATABASE` instead of `init`. It creates
no root credential. Start the provider only: a replica does not open its FFI
port, so its kernel cannot start. Add its name to the other hosts' peers.

Do not serve a replica's public directory. The public address must always lead
to the current leader, for both the kernel and the static files.

## Operating

Run these beside the running provider. It acts within about a second.

    skrynia-grant-database-host status DATABASE
    skrynia-grant-database-host switch DATABASE HOST
    skrynia-grant-database-host takeover DATABASE [--others-are-stopped]
    skrynia-grant-database-host resume DATABASE [--others-are-stopped]

**Planned switch.** Run `switch` on the leader. It stops serving, the named
host copies the rest and then leads. Nothing that was confirmed is lost.

**The leader failed.** Stop it or cut it off. On a replica, run `takeover` to
see how old its copy is and whether another replica has a newer one. Repeat
with `--others-are-stopped` to take over. If the old leader was still running,
both serve until they reach each other. Then the old one steps down and its
unshared changes are discarded.

**After either**, stop the old kernel, start the new leader's kernel and move
the public address. A kernel must be restarted whenever its provider changes
role, because each provider start needs a new shared RAM attachment.

**A leader restarted and does not serve.** A restarted leader first asks every
other host whether it was replaced. If one does not answer, it waits. If no
other host has taken over, run `resume --others-are-stopped`.

To remove a host for good, delete it from the others' peers and restart them.

## Tests

`cargo test --locked` copies between databases without a network: random
changes, repeated failovers, two mistaken takeovers, interrupted copies, the
log limit, and a measurement showing that a hundred times more data does not
increase the work. `../database-host/tests/qualify_replication.py` runs two and
three complete hosts.
