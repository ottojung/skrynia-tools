# Skrynia Tools (native v3)

Reusable native components for [Skrynia](https://github.com/ottojung/Skrynia).
The generic kernel executes user-supplied programs; application authority and
protocols are entirely userland.

## Components

- `program0/`: public program-ID dispatch, durable executable loading,
  advisory shared RAM caching and generic callback relay.
- `program-management/`: ordinary, independently authorized program creation,
  replacement and deletion. It cooperates with Program 0 using the common
  [repository protocol](docs/program-repository-protocol.md).
- `program-repository/`: shared layout constants and path encoding.
- `native-service/`: ordinary capability-authorized data, sealed versions,
  revision CAS, exact-key push subscriptions and durable hints.
- `src/client`, `src/wire/native`, `src/browser`: native Rust/WASM client
  with public routing IDs and independent read/write authority. Higher-level
  data protocols are optional.
- `web-admin-v3/`: static grant administration and file installation, plus a
  separate program-management page for the ordinary management program.
- `grant-cli/`: minimal CLI for the shared grant interface; see
  [grant client](docs/grant-client.md).
- `publication-root/` and `publish-provider/`: separate private publication
  lifecycle and explicit symlinks into a distinct nginx root.
- `webpush-sender/`: independently operated least-privilege outbound sender.
- `fullchain-integration/`: disposable compiled-stack acceptance.

Public invocation consists of a 32-byte program ID and opaque program payload.
IDs are not secrets. No global Program 0 authentication or specialized gateway
is required. Installed programs are trusted software, responsible for their
own caller-facing authority. Management must be limited to trusted users.
The shared grant request client, CLI and grant-centric web view are described
in [grant client](docs/grant-client.md).
See the [owner intent](docs/intent-records/program-dispatch.md),
[architecture](docs/architecture.md) and [security](docs/security.md).

## Qualification

Use the pinned compiled stack and the exact artifact verification procedure.
The reusable kit includes the ordinary management guest and its digest.
Initial provisioning is described in [program-management](program-management/README.md).
Run the tests and structural checks required by [AGENTS.md](AGENTS.md).
Hosted disposable acceptance is not authorization for production deployment.

Free Software under GNU AGPLv3 or later.
