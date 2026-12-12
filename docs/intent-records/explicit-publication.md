$id-2685837321855886
title: Explicit publish/unpublish publication, never implicit storage exposure
date: 2026/11/23
source: Antonina board issue jz99QdHOXdbtvKRbbitcbC-hail (transcribed owner request)
kind: requirement

No component may assume that private open_disk storage is directly servable by
nginx or another static host. Expose files only by explicit publish/unpublish.
Use a dedicated private publication kernel instance, not the public Program 0
instance, to invoke the named publication functions. Only configure the
publication provider on the private instance. Program 0 remains a generic
program-ID proxy with no publication policy.

Configured functions are available to programs evaluated in that instance
as well as to its root. The publication boundary is separate instance
configuration and its private credential, not a kernel rule about which
program may import a function. The publication root passes paths via a private
mailbox; the provider receives a ticket, not a descriptor or a memory pointer.

Only public regular files may be published. Tokens, private operator data and
private mutable objects must never be published, and no direct nginx alias of
storage may be created. A publication must be revoked before the file it names
is deleted or replaced, so a dangling link cannot re-expose later bytes.
Version switching and rollback must preserve this revocation order.

Use the kernel's typed named FFI for discovery and calls. The
[publication provider contract](../../publish-provider/README.md) defines the
signatures, wire format and mailbox layout. A native libskrynia provider may
replace HTTP only with equivalent discovery, results and effects. No fallback
or replay after a call begins or fails.
