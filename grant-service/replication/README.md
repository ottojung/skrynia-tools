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
per row in `change_log`. A replica sends its position. A leader that has
nothing new answers only after the next change, or after five seconds. Then it
sends the current contents of every row changed after that position. It makes at most five copies
per second, so changes in quick succession travel together. The replica fetches the
files it lacks, checks and syncs them, and then installs the rows and the new
position in one transaction. A failed copy changes nothing visible, and the
complete files it fetched are used by the next one. A file that was cut off
starts again. Eight files are fetched at a time. A copy that keeps failing is
repeated less and less often, down to once a minute.

- Work and space follow the number of changed rows and the bytes of new
  files. Each row costs an index lookup. Nothing scans the database, the
  object directory or the public tree.
- Records that every configured host has are deleted. When the log exceeds
  its limit, the host furthest behind is dropped from it and later gets a
  full pass, which compares all rows but fetches only missing files.
- A new replica also needs a full pass. The leader logs each one.
- The leader keeps replaced files while a replica is fetching: for ten
  minutes after its last request, and at most six hours for one copy.
- A period of leadership is called a term. Every start of a leader begins one,
  so changes made after restoring a backup are never taken for those that were
  made after the backup was taken.
- After a takeover, each host follows from its own position. A former leader
  undoes only the rows it had changed alone.
- A replica refuses a leader whose history does not include its own, and keeps
  its data. To give it that leader's data, replace its storage tree with an
  empty one made with `init-replica`. The same is needed after missing more
  than 256 terms.

Copying is asynchronous. **A takeover loses the changes that were not copied
yet, although clients were told that they succeeded. This includes
revocations: a token revoked just before a failure can work again.**

## Setup

**Keep the clocks of all hosts synchronized.** A term begins with the time. If
two hosts lead after a mistake, the one whose term is newer wins.

Set these on every host. Without `SKRYNIA_REPLICATION_PEERS` the provider runs
alone, as before.

| Variable | Meaning |
| --- | --- |
| `SKRYNIA_REPLICATION_NAME` | This host's name |
| `SKRYNIA_REPLICATION_PEERS` | Every other host: `name=http://address:port,...` |
| `SKRYNIA_REPLICATION_BIND` | Address for the other hosts, such as `10.0.0.1:17381` |
| `SKRYNIA_REPLICATION_SECRET_FILE` | File with a shared secret of 32 or more characters |
| `SKRYNIA_REPLICATION_POLL_MS` | Shortest time from one check to the next if nothing is new, 1 to 10000, default 1000 |
| `SKRYNIA_REPLICATION_LOG_PERCENT` | Log limit as a share of all replicated rows, default 25 |
| `SKRYNIA_REPLICATION_LOG_FLOOR` | Records always allowed, default 10000 |

The endpoint speaks plain HTTP. **Bind it only to an encrypted private
network**, such as WireGuard or an SSH tunnel. Never publish it.

To add a replica, prepare the same directories as for a new installation, but
create the database with `init-replica DATABASE` instead of `init`. It creates
no root credential. Start the provider only: a replica does not open its FFI
port, so its kernel cannot start. Then add its name to the peers of **every**
other host and restart each. A host refuses one that is not in its list. The
leader waits until it can ask every peer, so start the replicas first, or see
`resume` below.

A host that lost its disk is added again in the same way. Do not use another
host's backup for it. Limits given to `init` are local to each host, so give
the same ones to `init-replica`.

The endpoint accepts 128 connections at a time, and closes those that send no
request for ten seconds. A hostile machine inside the private network can use
them up. That stops copying and makes a restarted leader wait, but does not
disturb a leader that serves.

Do not serve a replica's public directory. The public address must always lead
to the current leader, for both the kernel and the static files.

## Operating

    skrynia-grant-database-host status DATABASE [--check SECONDS]
    skrynia-grant-database-host verify DATABASE
    skrynia-grant-database-host switch DATABASE HOST
    skrynia-grant-database-host takeover DATABASE [--others-are-stopped]
    skrynia-grant-database-host resume DATABASE [--others-are-stopped]

Run these beside the running provider. All but `status` and `verify` refuse to
work without it. `takeover` and `resume` return when the provider serves. `status` says
whether this host serves, waits or follows, when it last held everything its
leader had, when each other host last answered it, and when each last asked. A
link can fail in one direction only: copying then goes on, but the leader
waits after its next restart. The provider's log says why
it waits or cannot copy. In containers, run the command in the provider's one,
such as `docker compose exec ffi skrynia-grant-database-host status DATABASE`.

**Watch both hosts.** Nothing else tells you that copying has stopped. Run
`status DATABASE --check 120` regularly on each. It fails, with the reason, if
the leader does not serve, if the copy is older than 120 seconds, or if one
host does not hear from the other. It also fails while one
copy takes longer than that, as the first one may. The leader alone cannot tell why a replica
that still asks does not advance; only the check on the replica finds that.
The provider logs a problem when it begins, every hour while it lasts, and when
it has ended.

Run `verify DATABASE` now and then, above all on replicas. Like the provider, it
needs `SKRYNIA_USER_DIR`. It reads every file
that the database names and lists those that are damaged or missing. Copying
does not notice them, since it reads only new files. Create a damaged replica
again. On a leader, write or delete the object, or publish it again.

**Planned switch.** Run `switch` on the leader. It stops serving, the named
host copies the rest and then leads. Nothing that was confirmed is lost.
If the named host fails or loses its connection before it leads, or this provider is restarted from
outside during the switch, run `resume` here to call the switch off. If that
says that this host is a replica, the named host was already allowed to lead.
Look at its status, and stop it before you run `takeover` here.

**The leader failed.** Stop its provider. If you cannot, make sure that no
client reaches it, and stop it as soon as you can. On a replica, run `takeover` to
see how old its copy is and whether another replica has a newer one. Repeat
with `--others-are-stopped` to take over. If the old leader was still running,
both serve until they reach each other. Then the old one steps down and its
unshared changes are discarded.

**After either**, stop the old kernel, start the new leader's kernel and move
the public address.

**Restart the kernel whenever its provider was restarted**, also after
`resume`. Each start of the provider needs a new shared RAM attachment, and an
older kernel answers every request with an error.

**A leader restarted and does not serve.** A restarted leader first asks every
other host whether it was replaced. If one does not answer, it waits. If no
other host has taken over, run `resume --others-are-stopped`. The permission
holds until this provider stops. In Compose the kernel waits only as long as
the health check allows, 15 minutes with the supplied file. After that, start
both containers again and then run `resume`. **`resume` makes this host's data the right
one: changes that another host made as a leader in the meantime are lost.** A
host that waits while another one serves follows that one by itself, unless it
has changes that the other one lacks.

**No host serves, or one waits while another one serves.** Several hosts claim
the lead, or all of them follow. This happens after a restored backup, wrong
clocks, or a lost connection during several restarts. Decide whose data to
keep. `status` shows when each term began and when each replica was complete. A
higher position does not mean newer data. On the host to keep, run `resume` if
it is a leader, even if it serves, or `takeover` if it is a replica. The others
then follow it and lose what only they have. A host that still waits was
created with `init`: create it again with `init-replica`.

**A host was restored from a backup.** A restored replica just catches up. A
restored leader follows the host that leads now. If none does, it finds that
the others have newer data, and does not serve: to keep that data, run
`takeover` on another host. To return all hosts to the backup, first stop the
providers of all others. Then start the restored host, run `resume` or
`takeover` there, and start the others. A restored host that has already
followed another one has the newer data and must be restored again.

**A replica does not catch up.** Its `status` shows when it last held
everything, and its log says why it cannot copy. One damaged or missing file on
the leader stops every copy, because a copy is complete or not installed. The
log names the row and the file. If it names
`objects`, write or delete that object on the leader. If it names
`publications`, publish the key again from a good object, or withdraw it.
If it says that the file on this host is damaged, create this replica again.

**Removing a host for good.** Delete it from the others' peers and restart
them. The leader still knows it and waits, because the setting may have been
changed by mistake. Run `resume` once.

**Replacing the root.** `bootstrap` refuses to work on a replicated host. On the
leader, restart the provider without `SKRYNIA_REPLICATION_PEERS`, run `resume`,
stop it and run `bootstrap`. Then set the peers again and start it. The
replicas receive the new root like any other change.

## Tests

`cargo test --locked` copies between databases without a network: random
changes, repeated failovers with hosts that lag behind, mistaken takeovers,
restored backups, interrupted copies, the log limit, and a measurement showing
that a hundred times more data does not increase the work.
`../database-host/tests/qualify_replication.py` runs two and three complete
hosts.
