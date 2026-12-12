# Publication root program

A dedicated, generic root WASM for the operator-defined `publish` and
`unpublish` functions. Configure the provider URL only on this private kernel
instance, independently of the public Program 0 dispatcher. The publication
instance has its own operator root, private credential and user-root mailbox.
The provider reads the mailbox and a separate source artifact root, and
writes only to the distinct nginx publication root.

The public dispatcher does not import these functions and is not configured
with this provider. The kernel exposes configured functions to both the
root and any evaluated programs; it does not make publication imports
root-only. Keep the publication instance private and don't run unrelated
programs there. Publication is synchronous, not queued.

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

Directory outcomes are precise: a missing source directory is an invalid source
(provider code 3), an existing non-symlink destination node is a conflict
(code 4) and is never replaced, and unpublish of an absent path is idempotent
(code 0). The mailbox directory uses create-if-absent `mkdir`, so it works
whether the directory was missing or already present, and fails closed with a
mailbox error when a non-directory obstructs that path.

## Target ABI 3.2 port

Fixed imports use the owner-approved `skrynia_v3_2` namespace and the complete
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

The old 256-slot CAS staging arena is gone. There is no shared-RAM occupancy
byte, no cross-request fixed offset and no request-dependent resize, so
concurrent roots cannot overwrite each other's staged bytes. The only
application-level shared RAM protocol in this repository remains Program 0's
16 one-byte owner tags and its resource lease; this root does not use it.

`tests/check_target_abi.py` parses the compiled WASM and asserts the exact 3.2
signatures, the `skrynia_v3_2` namespace and the preserved provider signature.
The disposable `tests/real_wasm_chain.py` boots the real kernel and real
provider, drives the compiled root and checks root-token, path/security,
provider-failure and concurrent publication behaviour. The provider HTTP codec
is owned and built by the coordinator; this crate never edits it. Its legacy
`--overlap-total` threshold and `tests/slot_occupancy_model.py` described the
retired CAS arena; they are kept only as historical evidence, not as ABI 3.2
acceptance gates.

## Release deployment gate

To qualify this standalone publication stack, boot this root WASM through the kernel. A
deployment helper that POSTs directly to the HTTP provider is a diagnostic
convenience path only; it does not satisfy the WASM publication lifecycle gate
and must not be recorded as its substitute.

The downstream WASM-root gate is now qualified in disposable CI, not "NOT RUN":

- Apps PR #342 merged as `9e1781ec85e8ed4f15ad2b5b30f9a433a475b81e`,
  integrating the real WASM-root publication lifecycle and bounded activation
  (39/39 local lifecycle checks, 31/31 unit checks, exact-head CI green).
- Apps PR #350 head `d6fd2d50038f89f81a96eae07d33cdd307256943` merged as
  `735d186bd3b2ae8abe057f7b9677a8182a82d263` with 5/5 exact-head check-runs,
  including the `static-publication` workflow: 31/31 unit checks and a real
  lifecycle `ALL_OK`, with pinned source identities and the served publication
  contract recorded.

That evidence is historical and does not qualify changed artifacts or authorize
production deployment. The current shared-grant app release does not require
this standalone provider; see the [app release plan](https://github.com/ottojung/skrynia-apps/blob/main/docs/grant-release-plan.md).

## Build and verify

```sh
cargo build --locked --release --target wasm32-unknown-unknown -p skrynia-publication-root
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
  --results /tmp/opencode/wasm-publication-results.json

python3 publication-root/tests/slot_occupancy_model.py

python3 publication-root/tests/real_wasm_chain.py \
  --kernel KERNEL --provider PROVIDER --root ROOT_WASM \
  --overlap-total 300 --results /tmp/opencode/wasm-publication-overlap-results.json
```
