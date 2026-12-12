# Publication root program

A standalone root WASM for the operator-defined `publish` and `unpublish`
functions. To use **this root**, configure a separate private kernel instance
with its own operator root, publication credential and private mailbox. The
provider accepts explicit tickets and creates hard links in a distinct static
tree. nginx mounts that public subtree only.

This root is not necessary for the shared grant service. A kernel hosting the
grants program may configure the privately bound provider, and grant callers
request scoped publication through that program. Program 0 still has no
publication policy. The kernel resolves configured imports for both root and
evaluated programs, so install only code trusted for the exposed capabilities.
Neither deployment exposes the provider itself to public HTTP clients.

Provision the binary SHA-256 digest of a fresh 32-byte **publication**
credential at `security/publication-root.sha256` inside the publication
instance's configured operator root. Never reuse a management credential.
The old `security/program0.sha256` filename is not read: it belonged to an
earlier naming convention. Replace the private publication verifier while
the publication instance is stopped and update its publication client secret
before starting the new root. Public Program 0 requires no credential.

## Request and response

Request body to `POST /`:

```text
[version=0x01][32-byte publication credential][op: 1 publish | 2 unpublish][u32 LE path length][exact UTF-8 path bytes]
```

The response to this root's caller is one little-endian i32. This is separate
from the [typed provider request and response](../publish-provider/README.md#syscall-abi):

| Code | Meaning |
|---|---|
| 0 | provider confirmed success |
| 1..6 | provider failure (see provider ABI) |
| -1 | invalid/missing authentication, frame or path |
| -2 | mailbox allocation/write failure; no import was invoked |
| -3 | unknown outcome; the import may have taken effect |
| -4 | provider succeeded but request-file cleanup failed |

A trapping syscall produces no response at all; the caller must treat that as
unknown, never as success. Tickets are fresh random u32 values created with
create-only exclusive semantics, so concurrent requests cannot overwrite an
existing ticket file while it exists. This does not make ticket numbers globally
unique across time: a random u32 is only collision-protected by the currently
existing file. A pre-invoke write or close failure removes only the ticket file
this root just created, never a pre-existing colliding file. A trap or an
uncertain provider outcome can still leave a ticket behind. This repository
implements **no** age-based janitor or automatic reclamation. An operator may
reclaim such a file only in a quiesced maintenance window after the provider and
every potentially in-flight request for that exact ticket are known to have
finished, keyed on the exact ticket name. Never reclaim by age alone while
requests could still be in flight.

## Validation and authority

The root validates generic path grammar (bounded UTF-8, relative, no NUL,
newline, carriage return, backslash, absolute path, empty/`.`/`..` segments) and
rejects private roots. Under the qualified-path convention that includes both
root tokens (`operator/...` and `user/...`, so `user/publication-requests/...`
and `operator/security/...` are never published), plus the unqualified legacy
names (`security`, `programs`, `p0-programs`, `publication-requests`, `operator`, `private`,
`tokens`). Rejection happens before a ticket is written or the provider is
invoked. App names, release identity, manifest hashes and activation policy
remain application/deployment concerns; this program never encodes them.

A missing source or ancestor yields provider code 3. A symlink, directory
or special file obstructing the public key yields code 4, not a replacement.
An existing published regular-file link can be replaced explicitly; the
provider stages a hard link to the current source inode and swaps the public
name atomically. Unpublish of an absent public key succeeds without looking
up the source. For deployment, including `PATH_TO_PUBLICATION_STAGE` and
the single provider-visible mount, see the
[provider layout](../publish-provider/README.md#operator-layout).

The mailbox directory uses create-if-absent `mkdir`: a non-directory
obstruction fails the call before the import.

## Target ABI 3.3 port

Fixed imports use the owner-approved `skrynia_v3_3` namespace and the complete
21-function inventory. All buffer pointers and lengths are `u64` offsets into
this root's exported, non-shared linear memory: paths, random output and bulk
descriptor bytes are staged in a private reusable buffer, never in shared RAM.
`read`/`write` return the actual byte count (`0` is EOF/no progress, a short
count is progress, a negative count is an error before progress); the helpers
in `host/transfer.rs` repeat partial transfers and fail closed on zero
progress. `read1`/`write1`, `seek` and `cas1` keep their unchanged scalar
semantics. The root exports `skrynia_main(i32,i32)->i32` plus `memory`;
`publish` and `unpublish` import the typed `(i32)->i32` signature from the
ordinary `syscall` namespace. The configured provider receives the i32 ticket
in a typed frame; it cannot see the program's memory or descriptors.

Each request uses a unique live mailbox file. This root does not coordinate
through shared RAM. `tests/check_target_abi.py` verifies the compiled typed
imports and `tests/real_wasm_chain.py` exercises the real kernel, root WASM,
provider and nginx. It checks authentication, path validation, concurrent
tickets, inode identity and explicit pointer republish. The optional overlap
run holds one ticket at the provider while its peers complete.

## Release deployment gate

To qualify this standalone publication stack, boot this root WASM through the kernel. A
deployment helper that POSTs directly to the HTTP provider is a diagnostic
convenience path only; it does not satisfy the WASM publication lifecycle gate
and must not be recorded as its substitute.

Use exact built artifacts for each qualification. Historical lifecycle
evidence does not qualify a changed provider or authorize production
deployment. The shared grant program calls the same provider directly
through its scoped operations; it does not need this separate root.

## Build and verify

```sh
cargo build --locked --release --target wasm32-unknown-unknown \
  -p skrynia-publication-root -p skrynia-program0
python3 publication-root/tests/check_wasm_abi.py \
  --root target/wasm32-unknown-unknown/release/skrynia_publication_root.wasm \
  --generic-p0 target/wasm32-unknown-unknown/release/skrynia_program0.wasm
```

The checker asserts that the produced root imports both syscalls with
`i32 -> i32`, exports `skrynia_main`, has no foreign import namespace, and that
generic Program 0 imports no syscalls.

The real lifecycle test drives the compiled kernel, this WASM, the real
provider and real nginx:

```sh
python3 publication-root/tests/real_wasm_chain.py \
  --kernel KERNEL --provider PROVIDER --root ROOT_WASM \
  --results /tmp/wasm-publication-results.json

python3 publication-root/tests/real_wasm_chain.py \
  --kernel KERNEL --provider PROVIDER --root ROOT_WASM \
  --overlap-total 300 --results /tmp/wasm-publication-overlap-results.json
```
