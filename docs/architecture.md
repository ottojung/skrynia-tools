# Skrynia Tools architecture

Skrynia is a generic WASM execution kernel. Application protocols belong to
ordinary user-supplied programs. Tools provides optional components:

- **Program 0:** operator-selected root WASM, reading a public routing ID,
  coherently loading executable bytes into a shared RAM cache keyed by program ID,
  releasing every shared resource before evaluation, and evaluating the
  selected program with the transport descriptors. It has no
  authentication, application policy, transport awareness or post-eval
  cleanup.
- **Program management:** an ordinary program with independent management
  authorization. It creates, replaces and deletes executable files according
  to the common [repository protocol](program-repository-protocol.md).
  Installed programs are trusted software; the protocol is cooperative.
- **Direct SDK:** generic bulk transport I/O, disk, random and CAS-lock
  helpers for ordinary guests, calling the fixed `skrynia_v3_3` imports
  against each guest's own private memory. The shared grant service is its
  consumer; it is not an application registry or a separate service
  entrypoint. See [direct SDK](direct-sdk.md).
- **Web administration:** static assets on a separate trusted origin;
  ordinary grant operations for objects, grants and static application files,
  with operator-supplied credentials per session. A separate page operates the
  ordinary management program.
- **SQLite provider:** optional native named FFI for parameterized, bounded
  read/write batches on an operator-selected database. WAL allows concurrent
  readers; grant authority and transaction plans belong to userland. No
  transaction or lock outlives the FFI call.
- **Publication provider:** separate HTTP syscall service with a private
  ticket mailbox, explicit publish/unpublish and a distinct nginx root.
- **Web Push sender:** separate process with narrowly authorized hint access
  and outbound delivery.

The static host is separate from execution. A stable origin and release
entrypoint preserve each application's navigation and service worker boundary.
Building from an exact Git commit and publishing immutable static assets are
deployment concerns, not kernel operations.

## Explicit publication

Treat every file created through the Skrynia ABI as private. The operator
must not expose ABI storage, the mailbox or staging through nginx or another
static host. Explicit publication adds one public name for a regular source
inode, using a hard link staged outside the served tree and installed by an
atomic rename. The provider does not read or copy file contents; publication
cost does not depend on file size. The static host mounts only the public
subtree read-only. Unpublish removes the public name, not the source.

Two trusted programs can originate tickets:

- **Standalone publication root:** on its own private kernel, it validates a
  dedicated credential and generic relative path, writes a fresh
  `user/publication-requests/<8 hex>` ticket, calls the named import, and
  removes its request file on the non-trapping return path.
- **Shared grant program:** a kernel hosting the grant program may configure
  the same privately bound provider. The program authorizes each caller's
  explicit publication operation against the requested grant and object.
  Ordinary storage writes do not invoke publication. General callers only see
  the grant interface, not the provider or the mailbox.

The kernel does not make publication root-only: configured `syscall` functions
are available to both root and evaluated programs. Installation trust is the
boundary, and Program 0 remains an application-agnostic dispatcher. Requests
are synchronous; a trap or lost reply can leave an unknown outcome.

Never mutate a published inode in place. Replace the private name with a
fresh inode and publish the new version explicitly. Unguarded replacement of
a private name, including `active.json`, has no public effect. Republishing
atomically switches the public name without an unpublish/republish gap.

## Costs and failure boundaries

Stage code by content identity, seal it before activation, and activate by one
revision-checked mutation of the fixed-size active pointer. This operation does
not copy release bytes, scan historical releases or migrate application data.
Listing history and verifying artifacts have their own costs.

A rejected CAS is distinct from a missing or uncertain response. Reconcile
the authoritative state before another attempt. Separate static asset retention,
data migration and user-held authorization from code activation.

See [security](security.md) and
[web administration](../web-admin-v3/README.md).
