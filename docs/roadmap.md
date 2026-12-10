# Skrynia Tools roadmap

## Current components

Native Rust/WASM clients, optional cooperative data protocols, public program-ID
dispatch and ordinary management, ordinary native storage and code registry, browser
administration and isolated outbound push sender.

## Release work

- Reproducibly build and test compatible kernel, root and ordinary guests,
  manager, sender and app clients from exact revisions.
- Qualify the installed grant admin against the shared grant service,
  including retained application files and atomic entry-point switching by
  digest CAS.
- Qualify exact-key wake delivery, recovery, authorization and resource bounds.
- Provide a repeatable Git-based build and explicit `publish`/`unpublish`
  publication path with web-based version management and constant-work code
  rollback. Never rely on direct static serving of private storage.
- Validate per-app migration, backup, data authority and stable service-worker
  origin independently of code publication.

The application and operator determine data semantics. Production cutover is
distinct from source integration and disposable acceptance.
