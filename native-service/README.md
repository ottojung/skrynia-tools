# Direct guest helpers

This crate supplies the shared ordinary-guest helpers used by the direct
grant service. The public surface is:

- `cap`: the `Random` capability trait;
- `mlock`: `MutLock`, `NoLock` and the host `StdLock`;
- `direct`: bulk transport I/O, disk (`Disk`, `Reader`, `Staged`,
  `publish_staged`), stateless CAS locks (`Lock`), entropy (`Random`,
  `fill`), hex names, the shared import declarations (`direct::abi`) and
  the deterministic host fake (`direct::fake`).

Every helper calls the fixed `skrynia_v3_3` imports against the caller's
own private memory. There is no callback transport, gateway, selector or
injected import. A fresh descriptor may never alias the invocation
transport handles; only `ENOENT` means absence. Lock bytes are
caller-chosen: byte 0 is reserved for the grant service application lock
and byte 80 is the registry lease (see `skrynia-program-repository` and
`docs/direct-sdk.md`).

Run the host tests with:

```sh
cargo test --locked -p skrynia-native-service
```

Host tests cover atomic-write ordering, recoverable removal, lock
exclusivity and owner checks, and transport pumps. A host pass is not
compiled-guest acceptance.
