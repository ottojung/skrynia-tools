# Skrynia Tools architecture

Skrynia is a generic WASM execution kernel. Application protocols belong to
ordinary user-supplied programs. Tools provides optional components:

- **Program 0:** operator-selected root WASM, reading a public routing ID,
  coherently loading executable bytes from disk or advisory shared RAM,
  releasing every shared resource before evaluation, and evaluating the
  selected program with the transport descriptors. It has no
  authentication, application policy, transport awareness or post-eval
  cleanup.
- **Program management:** an ordinary program with independent management
  authorization. It creates, replaces and deletes executable files according
  to the common [repository protocol](program-repository-protocol.md).
  Installed programs are trusted software; the protocol is cooperative.
- **Direct SDK:** generic bulk transport I/O, disk, random and CAS-lock
  helpers for ordinary guests, calling the fixed `skrynia_v3_2` imports
  against each guest's own private memory. The shared grant service is its
  consumer; it is not an application registry or a separate service
  entrypoint. See [direct SDK](direct-sdk.md).
- **Web administration:** static assets on a separate trusted origin;
  ordinary grant operations for objects, grants and static application files,
  with operator-supplied credentials per session. A separate page operates the
  ordinary management program.
- **Publication provider:** separate HTTP syscall service with a private
  ticket mailbox, explicit publish/unpublish and a distinct nginx root.
- **Web Push sender:** separate process with narrowly authorized hint access
  and outbound delivery.

The static host is separate from execution. A stable origin and release
entrypoint preserve each application's navigation and service worker boundary.
Building from an exact Git commit and publishing immutable static assets are
deployment concerns, not kernel operations.

## Explicit publication

Private disk bytes are never assumed to be nginx-servable. Publication is an
explicit operation performed by the dedicated publication root program,
which authenticates its own credential and mints each ticket. Under the
direct ABI every evaluated program can import the configured `syscall`
FFI, including `publish`/`unpublish`; the boundary is installation trust
and credential possession, not an import rejection. Installed code is
trusted software, so only the publication root artifact is given the
mailbox and credential.
A dedicated generic root WASM, `skrynia-publication-root`, makes those imports
directly. The public Program 0 dispatcher has no
publication policy, and the native service keeps application semantics.

The separate publication root authenticates its own publication credential, accepts a bounded
framed request containing one relative path, validates only generic path
grammar and private-root exclusion, writes the path to
`user/publication-requests/<8 hex>` (the target namespace convention) on its private root-writable disk with a fresh
create-only u32 ticket, invokes the named import synchronously, removes its
request file, and returns the exact outcome. There is no queue and no effect
after the response: a trapping import yields no response and therefore an
unknown outcome. App/version authority stays in the application and deployment
configuration, never in the root program.

Any revocation of a mutable target happens before its private bytes are
replaced, so a stale link cannot expose later bytes.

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
