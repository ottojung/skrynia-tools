# Intent Records

Record current directly confirmed user intent, distinct from derived implementation decisions. See [applications](applications.md) for current deployment intent. Follow Volodyslav's format:

```text
$id-<16 random decimal digits>
title: Human-readable intent title
date: YYYY/MM/DD
source: @ottojung
kind: requirement

Self-contained statement of current user intent.
```

IDs must be random, unique, stable for an active intent, and not mnemonic. Kinds include requirement, preference, constraint, accepted-tradeoff and rejected-concern. An agent task prompt, existing repository artifact or inference must never be attributed to `@ottojung` as direct intent. Surface conflicts explicitly and remove superseded intent; Git carries its history.

- [Program-ID dispatch](program-dispatch.md) — random IDs, transport-independent proxy, lifecycle and RAM caching.
- [CLI](cli.md) — grant administration and installation of the ordinary static web admin.
- [App versions and rollback](app-management.md) — app inventory and constant-work code rollback intent.
- [Web administration](web-administration.md) — self-hosted web admin with release history, atomic backward and forward activation.
- [App origins](app-origins.md) — stable per-app hosts and relative-link releases.
- [Explicit publication](explicit-publication.md) — named publish/unpublish imports, shared-RAM exchange and revocation order.

- [Grant service](grant-service.md) — the shared grant interface, no legacy code, CI time.
- [Private storage](private-publication.md) — constant-work explicit publication by the grant service.
- [Remote FFI](remote-ffi.md) — shared RAM and two-container deployment.
