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

This core does not yet export a runnable WASM entry point or implement the
concrete disk/RAM adapter. The loader's WASM validation remains authoritative.
The header check merely rejects obviously invalid submissions. The management
program must be installed by an operator who trusts installed software.
