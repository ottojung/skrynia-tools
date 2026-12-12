# Skrynia Tools roadmap

## Current components

Public program-ID dispatch, ordinary program management, shared grant CLI and
web administration, explicit publication root/provider, an isolated outbound
push sender, and the shared direct guest SDK used by ordinary guests.

## Release work

- Reproducibly build and test compatible kernel, root and ordinary guests,
  manager, sender and app clients from exact revisions.
- Qualify the installed grant admin against the shared grant service,
  including retained application files and atomic entry-point switching by
  digest CAS.
- Provide a repeatable Git-based build and explicit `publish`/`unpublish`
  publication path with web-based version management and constant-work code
  rollback. Never rely on direct static serving of private storage.
- Keep the shared direct guest SDK limited to the adapters ordinary guests use;
  application registries and service protocols belong outside it.
- Validate stable service-worker origins independently of code publication.

The application and operator determine data semantics. Production cutover is
distinct from source integration and disposable acceptance.
