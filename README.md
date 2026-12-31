# Skrynia Tools (native v3)

Reusable native components for [Skrynia](https://github.com/ottojung/Skrynia).
The generic kernel executes user-supplied programs; application authority and
protocols are entirely userland.

## Components

- `program0/`: public program-ID dispatch, durable executable loading and
  advisory shared RAM caching. It releases every shared resource before
  evaluating the selected program; there is no gateway or relay.
- `program-management/`: ordinary, independently authorized program creation,
  replacement and deletion (supervisor plus embedded mutation worker). It
  cooperates with Program 0 using the common
  [repository protocol](docs/program-repository-protocol.md).
- `program-repository/`: shared layout constants and path encoding.
- `native-service/`: shared direct-ABI guest helpers (bulk transport I/O,
  disk, random, CAS locks) for ordinary guests; the shared grant service
  consumes them. See [direct SDK](docs/direct-sdk.md).
- `web-admin-v3/`: static grant administration and file installation, plus a
  separate program-management page for the ordinary management program.
- `grant-service/`: the shared grant service: the ordinary grant program, its
  native provider and the browser client. See the
  [protocol](grant-service/protocol.md) and
  [provider](grant-service/database-host/README.md).
- `grant-cli/`: minimal CLI for the shared grant interface; see
  [grant client](docs/grant-client.md).
- `ram-ffi/`: reusable userland shared-RAM buffer protocol and trap-safe
  named FFI invocation.
- `sqlite-provider/`: optional generic transactional SQLite FFI for trusted
  ordinary WASM programs, with private operator-selected database storage.
- `publication-root/` and `publish-provider/`: separate private publication
  lifecycle and explicit hard links in a distinct nginx root.
- `webpush-sender/`: standalone WebPush cryptography and transport library.
- `grant-delivery/`: grant-backed sender library built on `webpush-sender`.

Public invocation consists of a 32-byte program ID and opaque program payload.
IDs are not secrets. No global Program 0 authentication or specialized gateway
is required. Installed programs are trusted software, responsible for their
own caller-facing authority. Management must be limited to trusted users.
The shared grant request client, CLI and grant-centric web view are described
in [grant client](docs/grant-client.md).
See the [owner intent](docs/intent-records/program-dispatch.md),
[architecture](docs/architecture.md) and [security](docs/security.md).

## Qualification

Use the independent dispatcher, management and publication qualification tests.
`scripts/qualify-grant-service.sh KERNEL_CHECKOUT` builds and qualifies the grant
service, its CLI and its web administration on the pinned kernel.
Initial provisioning is described in [program-management](program-management/README.md).
Run the tests and structural checks required by [AGENTS.md](AGENTS.md).
Hosted disposable acceptance is not authorization for production deployment.

Free Software under GNU AGPLv3 or later.
