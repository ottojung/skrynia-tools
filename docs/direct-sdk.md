# Direct SDK for ordinary guests (ABI 3.3)

Every evaluated program is an ordinary guest: it imports the same fixed
`skrynia_v3_3` kernel imports and configured `syscall` FFI as the root,
against its own private linear memory, with entrypoint
`skrynia_main(input_fd: i32, output_fd: i32) -> i32`. Buffer addresses are
u64 offsets into the instance's exported `memory`. There is no callback
import, selector, gateway or injected import. Return zero on success and a
negative status on failure; traps report negative and a positive result is
invalid.

## Fixed imports

The 21 fixed imports are inventoried in `src/sdk::abi` (`MODULE`,
`fixed`, `names`); deployment-time selection is `check_imports` and
discovery shapes are `parse_list`/`parse_version` (the `/version` document
advertises `"abi":"skrynia_v3_3"`). Scalar decoding is `src/sdk::scalar`
(`read1`, `write1`, `seek`, `cas1`, `bulk`) and `eval_status` maps an eval
result to success only on exact zero. `eval(code, size, input_fd, output_fd)`
snapshots code from the caller's memory, runs it with a fresh store and
the moved descriptor table, and restores the table on every outcome:
handles keep their identity, child changes to the table or cursors remain,
and nothing is closed implicitly.

Size a writable file or shared RAM with `truncate(fd, min, max)`. The two
bounds are signed 64-bit lengths; `-1` omits a bound. Use `(n, n)` for
exact sizing, or `(required, -1)` to grow only. The kernel clamps the
current length in one operation and leaves descriptor cursors unchanged.

## Shared guest helpers

`skrynia-native-service::direct` is the shared implementation behind the
inventory, so guests do not duplicate it:

- `Disk` (with `Reader`, `Staged`, `publish_staged`): bounded reads,
  chunked staged writes, atomic same-directory renames with parent syncs,
  recoverable removal and directory listing. Only `ENOENT` means absence.
- `Lock::new(byte, tag)`: stateless shared-RAM CAS lock at a caller-chosen
  byte. Each operation opens a RAM view, ensures the byte exists with
  minimum-only truncation, performs one CAS and closes the view.
- `Random` / `fill`: kernel entropy for secret IDs.
- `read_all` / `write_all`: whole-buffer transport pumps over explicit fds.
- `hex`: lowercase hex for temporary names.
- `direct::abi`: the shared import declarations; `direct::fake` is the
  deterministic host fake guests use in their own tests.

A fresh descriptor may never alias the transport handles. Short bulk
counts are progress and are repeated; `0` is EOF (read) or failure
(write); negatives are hard errors. Sync parents after renames, removals
and directory creation; a failed close is a real failure.

## Lock bytes and trap safety

- Byte 0 is reserved for the grant service application lock. Program 0
  and management never touch it.
- Byte 80 is the registry lease (`0` free, `1..=16` Program 0 owner tags,
  `17` the management writer tag). Application locks must not reuse it.
- A direct CAS lock held across fallible logic can remain held after a
  trap: the kernel reports the trap as a negative eval result but does not
  run guest cleanup. Structure recovery in application userland: a thin
  supervisor claims the application-owned byte, evaluates an internal
  worker with the transport descriptors, releases on every outcome and
  returns the worker's result. Between claim and release the supervisor
  performs no other fallible work. The residual trap window (allocator
  failure inside the supervisor itself) is documented, not silently safe;
  shared RAM is volatile across restarts, which clears an orphaned byte.

## Coordinated migration notes for Apps

- The `cb-io` feature and the `p0.invoke`/`_start` guest surface are gone;
  repin `skrynia-native-service` to the direct-ABI Tools revision.
- Only `cap::Random` and `MutLock` survive from the old surface; the
  callback `Disk`/`Eval` traits and the `gateway` module are removed.
- Move the grant service lock from the registry lease byte to byte 0 and
  adopt the supervisor/worker structure (or an equally trap-safe,
  explained equivalent). Preserve journal semantics: stage, sync, rename,
  sync parents, never replay after an uncertain outcome.
- The wire protocol is unchanged: `[32-byte program ID][payload]` in,
  response bytes out.
