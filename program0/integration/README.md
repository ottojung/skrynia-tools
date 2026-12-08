# Compiled public-ID dispatcher integration

The real disposable fixtures boot the pinned generic kernel with Program 0
as root and ordinary programs provisioned in the user repository. They
never use production data or a global bearer credential.

The `Program ID lifecycle` workflow builds and tests:

- `program_id_lifecycle.py`: separate ordinary management authority, creation,
  distinct IDs, replacement/cache invalidation, deletion, restart.
- `target_p0_http.py`: exact opaque echo, unknown and truncated IDs, trapped
  child recovery and sixteen concurrent requests.
- `staging_boundary.py`: exact executable limit and overflow rejection.
- `t10_lock_http.py`: deterministic shared lease contention and trap cleanup.

`target_p0_ops.py` exercises descriptors, randomness and access modes against
compiled guests in Native components CI. Native service, administration and
fullchain tests preserve application data and capability assertions.

See the [repository protocol](../../docs/program-repository-protocol.md),
[management provisioning](../../program-management/README.md) and CI workflows
for exact build commands. The T2/T8/T10 evidence files are historical
records, not current release qualification. The retired token-based fixture
and gateway can be retrieved from Git history if needed for historical replay.
