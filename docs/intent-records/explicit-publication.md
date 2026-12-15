$id-2685837321855886
title: Explicit publish/unpublish publication, never implicit storage exposure
date: 2026/12/15
source: Antonina board issue jz99QdHOXdbtvKRbbitcbC-hail (transcribed owner request); clarified in owner design review 2026/12/12
kind: requirement

Treat all ABI-created files as private. The operator must not expose that
storage, shared RAM, or any private staging directory, via nginx or another
static host. Make public only specifically authorized regular files via
explicit publish/unpublish. Program 0 remains a generic dispatch program with
no publication policy.

The standalone publisher uses a private kernel and its own credential. A
kernel hosting the shared grants program can configure the privately bound
publication provider; the grants program authorizes publication with its
ordinary scoped grant model. Ordinary storage operations do not publish by
implication. Configured functions are available to both root and evaluated
programs; install only trusted programs for those capabilities. Neither
public callers nor nginx get the provider's shared RAM backing or private
source storage. Exchange path data via offsets and lengths in the existing
open_ram object, not persistent request ticket files or private WASM
linear-memory pointers.

Publishing must be independent of file size: create an explicit public hard
link to the selected private inode, not a copy or a symlink through private
storage. Expose only the provider-owned public subtree to the static host.
Publish a replacement explicitly and atomically; do not edit a published
inode in place. A private name replacement does not change the public entry.
Use unpublish to revoke that entry, not a write to the private path.

Use the kernel's typed named FFI for discovery and calls. The
[publication provider contract](../../publish-provider/README.md) defines the
currently implemented signatures and wire format; replace its mailbox
mechanism with shared RAM. The standard deployment uses the generic kernel
executable and one separate trusted provider container. No fallback or replay
after a call begins or fails.
