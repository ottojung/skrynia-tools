# Explicit publication provider

A trusted local filesystem capability. The standalone HTTP binary exposes
named `publish` and `unpublish` FFI, while the SQLite grant provider uses
the same native hard-link implementation under its transaction authority.
Neither exposes a public storage API.

## Operator layout

Set `PATH_TO_SKRYNIA_DISK` to the private source root,
`PATH_TO_NGINX_SKRYNIA_ROOT` to the provider-owned public root, and
`PATH_TO_PUBLICATION_STAGE` to a private staging directory. These are
distinct, non-overlapping directories on one provider-visible mount.
Only the public root is exposed read-only to nginx. Mount neither source,
staging, nor shared RAM in the static host. All operations use pre-opened
directory descriptors and reject symlink traversal and nonregular sources.
The provider may create public ancestors, but does not create private sources.

For the standalone HTTP binary, also set `SKRYNIA_RAM_DIR` to the same
private tmpfs directory used by the generic kernel. Run both with access
to the same owner UID and private network. `PUBLICATION_PROVIDER_BIND`
defaults to 127.0.0.1:8787; never publish this port to untrusted callers.
Start the provider listener before starting the kernel. Discovery pins
the live RAM inode. Restart the pair together, stopping the kernel first.
The provider rejects an attachment whose owner has exited. There are no
persistent request files.

## Syscall ABI

Discovery at `GET /syscalls_list` returns the two names with exact signature
`(i64,i64,i64,i64)->i64`. POST to the named route using version-1 typed FFI:
header bytes 1,4, then four values (tag 0x40, eight little-endian bytes)
representing slot offset, generation, path byte length, output capacity.
Capacity is exactly 4 and path length at most 4096. The response is version
1, count 1, tag 0x40 and little-endian i64 result length (4 on success).
The path and four-byte little-endian status are in the slot in shared RAM.

The [common RAM FFI protocol](../ram-ffi/README.md) defines ownership and
generation fencing. A malformed signature or limit returns HTTP 400; a
stale, out-of-range, duplicate or uncertain execution returns HTTP 500.
Discovery without a live owner returns HTTP 503. No retry or fallback
occurs after invocation. A returned four-byte status has these meanings:

| Code | Meaning |
| --- | --- |
| 0 | Confirmed success |
| 2 | Invalid relative path |
| 3 | Invalid or missing regular source |
| 4 | Conflicting public node |
| 5 | I/O failure before confirmed effect |
| 6 | Internal failure |

Publishing creates a hard link to the selected regular inode, stages it in
the private staging root, and atomically replaces the public regular entry.
No object bytes are copied. A private path replacement leaves the earlier
public inode intact. Private inode contents must not be mutated in place
after publication. Unpublish removes the public link, without deleting
the source. It is idempotent for an absent key even when the source has
been removed. A directory, symlink or special destination is a conflict,
never silently removed or followed. Unknown outcomes require reconciliation
with the authoritative state, not automatic replay.

## Qualification

```sh
cargo test --locked --all-targets --manifest-path publish-provider/Cargo.toml
cargo clippy --locked --all-targets --manifest-path publish-provider/Cargo.toml -- -D warnings
cargo fmt --manifest-path publish-provider/Cargo.toml --all -- --check
podman build -f publish-provider/Dockerfile -t skrynia-publish-provider:test .
CONTAINER_ENGINE=podman bash publish-provider/container_smoke.sh skrynia-publish-provider:test
```

The real compiled-root chain is described in
[publication-root](../publication-root/README.md). Neither disposable test
authorizes production migration.
