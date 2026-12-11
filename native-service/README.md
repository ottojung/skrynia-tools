# Generic callback SDK

This crate supplies the ordinary-guest callback adapters used by the shared
grant service. The public surface consumed there is:

- `cap`: the `Disk`, `Eval` and `Random` capability traits;
- `mlock`: `MutLock`, `NoLock` and the host `StdLock`;
- `cb_guest::cap`: `CbDisk`, `CbLock`, `CbRandom`, `FileReader` and
  `StagedFile`;
- `cb_guest::fd`: framed request input and response output.

The adapters reach the evaluator through `p0.invoke` using
`gateway::{codes, ops, stream, Transport}`. The transport carries opaque
bytes; it does not interpret application payloads.

Build the wasm32 adapters with:

```sh
cargo build --locked --release --target wasm32-unknown-unknown \
  -p skrynia-native-service --features cb-io
```

`native-service/integration/verify_target_wasm.py` remains the import-surface
verifier used by the Apps shared-grant CI; its regression test is next to it.

This crate is not the root program and has no deployment authority. Host
tests cover malformed callback frames, descriptor leaks, atomic-write
ordering and retry after each ancestor-sync failure. A host pass is not
compiled-guest acceptance.
