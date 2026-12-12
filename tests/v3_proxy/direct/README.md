# Direct-ABI compiled fixtures

`real_scope.py` runs the real compiled Program0 and a synthetic ordinary WASM
guest against a disposable generic kernel. The guest uses the same
`skrynia_v3_2` imports and `skrynia_main(input_fd, output_fd)` entrypoint as the
root. The fixture verifies that the evaluated program reaches both the
operator and user roots directly, that the kernel still rejects malformed root
tokens, traversal, absolute paths and symlink escapes, that a closed descriptor
stays dead, and that a later request succeeds after a deliberate guest trap.

There is no gateway and no privilege layer: the operator-selected ordinary
service receives the same direct ABI as root. Path grammar, no-follow walking
and descriptor access modes are kernel guarantees. Program0's own wire tests
are supplemental guards.

`modes/` checks descriptor access modes directly: read-only rejects writes and
truncation, write-only rejects reads, directory descriptors reject byte I/O,
closed and unknown handles return `-2`, and empty or access-less open modes are
rejected without touching the seed file.

Both compiled fixtures run in the `program0-components` CI job. The probes are
built from the checked-in Rust source using Rust 1.93.0 and
`wasm32-unknown-unknown`; they use only synthetic credentials and private files
in a temporary directory. No production configuration or data is read.
