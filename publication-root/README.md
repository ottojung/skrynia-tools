# Standalone publication root

An independently authenticated root WASM for a private generic Skrynia
kernel. It publishes or unpublishes one relative path through the named
typed HTTP FFI. For the ordinary grant service, publication instead uses
the common scoped grant operations and the SQL/publication provider.

## Authority and wire

The operator provisions the 32-byte SHA-256 digest of a private 32-byte
publication token at `operator/security/publication-root.sha256`.
The verifier is exact-length and compared in constant time. Keep both
the token and the verifier outside every static root.

The root input is version byte 1, the 32-byte token, an operation byte
(1 publish, 2 unpublish), a little-endian u32 path length, and that many
UTF-8 path bytes. The root rejects malformed framing, invalid credentials,
paths over 4096 bytes, absolute paths, empty, dot or traversal segments,
NUL, CR, LF, backslash and qualified/private first components. The response
is one little-endian i32. Status 0 is confirmed success, 2–6 are provider
statuses, -1 is invalid request or authority, and -3 is unknown outcome.
Do not replay a publication whose outcome is unknown.

## Transport

After authentication and validation, allocate a generation-fenced shared
RAM slot and write the exact path bytes into it. The root invokes an
embedded minimal WASM trampoline with `eval`. Only that child imports
`syscall.publish` and `syscall.unpublish`; the root imports fixed ABI 3.3
functions. A trap is contained by eval so the parent can release or
abandon the slot. Active abandoned slots are not reused before provider
completion. No persistent ticket or request directory exists.

See [shared RAM FFI](../ram-ffi/README.md) and the
[provider's contract](../publish-provider/README.md). The private kernel
and provider mount one common private tmpfs. The source, public and staging
roots are distinct directories on one provider-visible mount. Never serve
ABI storage or shared RAM directly. The kernel does not restrict named FFI
imports to roots: only install trusted programs in this instance.

## Qualification

Build the root and generic dispatcher with Rust 1.93 and the wasm32 target:

```sh
cargo build --locked --release --target wasm32-unknown-unknown -p skrynia-publication-root -p skrynia-program0
python3 publication-root/tests/check_wasm_abi.py --root target/wasm32-unknown-unknown/release/skrynia_publication_root.wasm --generic-p0 target/wasm32-unknown-unknown/release/skrynia_program0.wasm
python3 publication-root/tests/check_target_abi.py --root target/wasm32-unknown-unknown/release/skrynia_publication_root.wasm
```

Run the real kernel/provider/compiled WASM/nginx chain using independently
built artifacts and disposable storage:

```sh
python3 publication-root/tests/real_wasm_chain.py --kernel KERNEL --provider PROVIDER --root ROOT_WASM --nginx NGINX --results results.json --overlap-total 32
```

The overlapping-call fixture holds one request while peers publish
independent paths; it checks byte-exact results and that private user
storage remains empty. This is not production deployment authorization.
