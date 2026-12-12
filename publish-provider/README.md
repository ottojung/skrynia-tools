# skrynia-publish-provider

A small, independent HTTP provider for the operator-defined `publish` and
`unpublish` syscalls. It is **not** Skrynia kernel code, not Program 0, not a
CLI, and not an administrative tool. It has no command-line parser; all
configuration comes from the environment.

## Trust boundary

The kernel sees only a numeric ticket. Path data crosses the boundary through
an **operator-private mailbox**, never through the kernel RAM or a public HTTP
parameter. The provider binds a loopback address only and exposes exactly one GET discovery endpoint and two POST operation endpoints. It never serves source bytes and never reads kernel memory.

Configure four disjoint roots:

| Environment variable | Provider access | Purpose |
| --- | --- | --- |
| `PATH_TO_PUBLICATION_REQUESTS` | read-only | Private mailbox of ticket files |
| `PATH_TO_SKRYNIA_DISK` | lookup only | Approved source-artifact root; not a web root |
| `PATH_TO_PUBLICATION_STAGE` | read/write | Private staging for pending hard links |
| `PATH_TO_NGINX_SKRYNIA_ROOT` | read/write | Provider-owned document root; nginx mounts only this subtree, read-only |

The same relative path is the source and public key. On `publish`, the
provider pins the inspected regular source inode, makes a hard link in
private staging, and atomically renames that link to the public key. There
is no copy, content read or hash: work is independent of file size, though
path depth and filesystem metadata I/O still cost time. A symlink, directory
or special file at the destination is a conflict. Existing regular output
can be replaced; only this provider may write the public and staging roots.
`unpublish` removes only the named public link, even if its private source
name is now absent. Already-open files and external caches are not revoked.

Do not edit or truncate published source inodes in place. The public link
shares the same inode and would show those edits immediately. Finish writing
and sync each new file before atomically replacing the private source with the
new inode. Neither replacing nor deleting that private name changes the
public content; explicitly publish the key again to switch it, or unpublish
to remove it. This is also the rule for a mutable pointer such as
`active.json`. Repeated publication of the same inode keeps the public link
unchanged. Unpublishing an absent name succeeds.

### Operator layout

ABI-created storage is private by default. Never put the ABI storage,
operator directory, mailbox or publication staging under a web-served root.
For example, mount one host directory as `/srv/publication` in the provider
container, with three disjoint subdirectories:

```text
/srv/publication/source   PATH_TO_SKRYNIA_DISK
/srv/publication/stage    PATH_TO_PUBLICATION_STAGE
/srv/publication/public   PATH_TO_NGINX_SKRYNIA_ROOT
```

The source, stage and public directories must share **one mount in the
provider's namespace**, not separate binds of the same filesystem. Startup
checks Linux mount IDs. There is no cross-mount copy fallback. Configure the
provider under the source inode owner's UID for Linux hard-link permissions
and provide its normal private `/proc/self/fd` view. The provider does not
write the source's bytes or permissions; a dedicated separate read-only
source bind would prevent hard-linking. Stage is private to the provider.
Keep the mailbox separate from the source tree and bind it read-only at
`/srv/publication-requests`.

For a grants deployment, point the source at private
`user/grant-service/store` and the mailbox at
`user/grant-service/publication-requests`; arrange the public and stage
directories on the same mount, outside all ABI-controlled roots. The kernel
must never see either public or staging storage within its ABI roots.
Mount **only** the host public directory read-only at, for example,
`/srv/public` in nginx:

```nginx
root /srv/public;
disable_symlinks on;
```

Do not mount the common parent or source in nginx. Hard links preserve source
inode modes; the operator must ensure nginx can read files explicitly selected
for publication (for example, a suitable host umask or ACL), while keeping
private directories inaccessible. Provision an empty provider-owned public
directory. Do not reuse a directory of old symlinks as the static root.

## Syscall ABI

The target Skrynia kernel posts to `<SKRYNIA_SYSCALL_URL>/<name>`
with a typed integer wire body. Both operations have exactly one i32
argument and one i32 result; all 32 bits are preserved as unsigned tickets
or result codes. The body is seven bytes: version `0x01`, count `0x01`,
type tag `0x32`, then four little-endian bytes. A successful response is
HTTP 200 with the same layout. Invalid version, count, type, length or
trailing bytes receive HTTP 400 before any publication effect. Unknown
function routes receive HTTP 404. The old four-byte wire is not accepted.

Set `SKRYNIA_SYSCALL_URL` to the privately bound provider on the kernel
that runs the standalone publisher or hosts the shared grant program.
Do not expose this provider to public HTTP clients. The shared grant program
authorizes the requested publication scope; Program 0 dispatches without
publication policy.
`GET /syscalls_list` returns ordered type metadata:

```json
{"functions":[{"name":"publish","params":["i32"],"results":["i32"]},{"name":"unpublish","params":["i32"],"results":["i32"]}]}
```

The provider does not advertise copy or require access to caller RAM or
descriptors. Provider POST /version is optional; this provider uses the
discovery endpoint alone.

Result codes (u32 bit patterns):

| Code | Meaning |
| --- | --- |
| 0 | success |
| 1 | missing, non-regular or symlinked ticket file |
| 2 | invalid path bytes/grammar |
| 3 | invalid source: absent, non-regular, or symlinked source/ancestor |
| 4 | destination conflict: symlink, directory/special file at the key, or obstructed ancestor |
| 5 | I/O error before publishing or removing the public name |
| 6 | internal invariant failure |

A directory sync failure after the public change returns HTTP 500, not a
known rejection. A lost reply can also leave the outcome unknown. Reconcile
the public key before attempting another mutation.

This HTTP service defines the publication syscalls' operational behavior. A
custom executable using `libskrynia` may eliminate the HTTP transport only
by reproducing this complete discovery list and the same results and effects.
There is no separate class of syscall names or precedence rule.

## Mailbox contract

The writer (the WASM userland bridge) allocates a fresh u32 ticket without
overwriting concurrent requests, creates one file named by exactly eight
lowercase hex digits of the ticket in `PATH_TO_PUBLICATION_REQUESTS`, writes
the exact UTF-8 relative path bytes with no trailing newline, invokes the
named import, then removes its request file. Providers only read these files;
the result returns in the HTTP body, so there is no result file and no
provider write to the mailbox.

The path grammar matches the kernel's `clean_relative` plus the mailbox
contract: non-empty UTF-8, no NUL/backslash/newline, no `//`, no trailing `/`,
no absolute path, no `..` segment, `.` segments ignored, at most 4096 bytes,
and never the private `publication-requests` directory itself. The provider is generic over valid relative file paths and does not hardcode an
application namespace; the migration/root writer enforces application-level
authorization and public/private policy. The source root must be disjoint from
mailbox/operator secrets, and the provider never serves private trees. Path lookup stays within operator-provisioned, pre-opened roots without
following any source or output symlink. Publish and unpublish calls are
serialized in-process. Run just one provider for a given root pair.

## Testing and container

```sh
cargo test --locked --all-targets --manifest-path publish-provider/Cargo.toml
cargo clippy --locked --all-targets --manifest-path publish-provider/Cargo.toml -- -D warnings
cargo fmt --manifest-path publish-provider/Cargo.toml --all -- --check
podman build -f publish-provider/Dockerfile -t skrynia-publish-provider:test .
CONTAINER_ENGINE=podman bash publish-provider/container_smoke.sh skrynia-publish-provider:test
```

The Rust tests spawn the real binary over loopback HTTP and cover `GET /syscalls_list`,
hard-link inode identity, atomic republish, source removal, concurrent tickets,
missing tickets, hostile path grammar, and incompatible or symlinked nodes.
The container smoke verifies typed calls and opening the publication from a
consumer container that sees only the read-only public subtree.

### Disposable target kernel transport smoke test

Build the target Skrynia kernel and this provider independently, then run
`KERNEL_BIN=/absolute/path/to/skrynia-server PROVIDER_BIN=/absolute/path/to/skrynia-publish-provider python3 publish-provider/target_kernel_smoke.py`
from the tools repository root. The test uses temporary roots, loopback ports,
and a scalar-only WASM fixture. It verifies typed discovery, the kernel
version metadata, and actual idempotent publish/unpublish effects. It does
not qualify the publication-root WASM, Program 0, Program 1, apps or production.
