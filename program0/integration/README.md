# Compiled public-ID dispatcher integration

The real disposable fixtures boot the pinned generic kernel with Program 0
as root and ordinary direct-ABI programs provisioned in the user repository.
They never use production data or a global bearer credential. Every evaluated
program exports `skrynia_main(input_fd, output_fd)` and imports the same
`skrynia_v3_2` functions as the root; there is no callback selector or
gateway.

The `Program ID lifecycle` workflow builds and tests:

- `program_id_lifecycle.py`: separate ordinary management authority, creation,
  distinct IDs, replacement/cache invalidation, deletion, restart, and real
  management worker trap recovery while holding the registry lease.
- `target_p0_http.py`: exact opaque echo, unknown and truncated IDs, trapped
  child recovery and sixteen concurrent requests.
- `staging_boundary.py`: exact executable limit and overflow rejection.
- `t10_lock_http.py`: deterministic shared lease contention and trap cleanup.

`target_p0_ops.py` exercises descriptors, randomness and access modes against
compiled direct-ABI guests in Native components CI. Native service,
administration and fullchain tests preserve application data and capability
assertions.

See the [repository protocol](../../docs/program-repository-protocol.md),
[management provisioning](../../program-management/README.md) and CI workflows
for exact build commands. The T2/T8/T10 evidence files are historical
records, not current release qualification. Retired callback-ABI fixtures can
be retrieved from Git history if needed for historical replay.
