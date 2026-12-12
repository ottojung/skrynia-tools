# Program management lifecycle core

This crate implements a candidate ordinary management program's authenticated
create, modify and delete operations. It is not Program 0, and its credentials
are not part of public invocation. The program-ID dispatch intent lives in
../docs/intent-records/program-dispatch.md.

The wire proposal for this management program alone is:

    32-byte management credential | opcode:u8 | operation payload

Opcode 0 creates a program from WASM bytes, 1 replaces the executable at a
32-byte ID, and 2 deletes a 32-byte ID. The payload for 1 is the ID followed
by WASM bytes. No trailing bytes are permitted for deletion. The response is
a signed little-endian i32 status, followed by the allocated ID for successful
creation only. The header is not a Program 0 protocol. The management program's
credential verification and replacement semantics are implementation choices.

The repository trait is the injected machine adapter. It must implement the
shared registry/cache protocol, acquire the cooperative lock, invalidate
cached code before persistent mutation, and publish durably. A verifier is
separate from public program IDs. Failed verification does not perform any
mutation. An uncertain outcome is not success and must not be replayed blindly.

The WASM entry is a thin supervisor: it reads the 32-byte credential,
verifies it, claims the registry lease (byte 80, writer tag 17), evaluates
the embedded mutation worker (`program-management-worker`) with the
remaining request on the same input descriptor, releases the lease on
every eval outcome, and returns the worker's status. A trapped worker is
a negative eval result, so the lease cannot stay held; recovery lives in
management userland, never in Program 0. Ordering note: the lease is now
claimed before worker evaluation rather than inside the mutation itself;
denial and busy are still answered before any mutation, and a release
failure after a successful worker makes the outcome uncertain. The worker
imports only the fixed `skrynia_v3_2` kernel imports against its own
private memory. Build order matters: build the worker first so the
supervisor embeds the real bytes. A missing, empty or wrong-version
worker fails the WASM build; host tests and the worker library do not
embed a placeholder:

    cargo build --locked --release --target wasm32-unknown-unknown \
      -p skrynia-program-management-worker
    cargo build --locked --release --target wasm32-unknown-unknown \
      -p skrynia-program-management

Override the worker location with `SKRYNIA_MGMT_WORKER_WASM`. The
supervisor artifact embeds the worker and must stay within the
2,096,000-byte program limit.
The header check merely rejects obviously invalid submissions. The management
program must be installed by an operator who trusts installed software.

## Initial provisioning

The compiled lifecycle fixture in the generic Program 0 CI exercises the
built management program, dispatcher and kernel bytes directly. Verify the
exact source heads in the workflow; do not reuse an earlier artifact set
without the management program.


With the instance stopped, provision the ordinary manager guest in
`user/p0-programs/<64 lowercase hexadecimal ID>.wasm` relative to the
configured user root (i.e. `p0-programs/<id>.wasm` inside that root).
Generate a random 32-byte public program ID and an independent random
32-byte management credential. Provision the binary SHA-256 digest of the
credential as `security/program-management.sha256` inside the user root;
create the registry and security directories before serving. Keep the
credential private; the program ID need not be private. Other installed
programs are trusted and may access the same user storage. The verifier is
an ordinary management-program authorization policy, not a Program 0 policy.

A public management request is the manager ID followed by its own
credential/opcode/payload. An ordinary application invocation is simply
its program ID followed by its payload. Do not substitute a management
credential for an application ID or configure any global Program 0 token.

Writes use exclusive temporary files, sync the file, close, atomically
rename, then sync the parent directory while holding the repository lease.
An ambiguous result must be reconciled rather than automatically retried.
Do not modify registry files out of band while requests are active.

## Browser operator interface

The static administration bundle includes `program_management.html`.
Serve it only on an operator-reviewed HTTPS origin (or a disposable loopback
origin) with the same-origin `/_skrynia/` route to the generic dispatcher.
Enter the public manager ID, the independent management credential and the
requested operation. The credential is not persisted or added to a URL.
Creation returns the allocated public ID; replacement preserves the selected
ID. Only install WASM modules whose authors and behavior you trust.

A lost, malformed or uncertain reply disables further mutations on the page
until the operator acknowledges independent reconciliation. In particular an
uncertain creation may have committed without returning its allocated ID:
quiesce the instance and compare the registry with the intended installation
before attempting another create. A credential-free pending bit survives reload in the same browser tab.
Refreshing the page or opening another client is not reconciliation.

## Compiled lifecycle fixture

Build the kernel and the Program 0 and management WASM guests, then run
`program0/integration/program_id_lifecycle.py` with the kernel and WASM
paths plus the echo and marker fixture WASMs. The fixture provisions only
disposable storage, tests unknown IDs and independent authorization, and
checks replacement/deletion across restart.
