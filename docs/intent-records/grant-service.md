$id-5136618629092326
title: Shared grant interface for all applications
date: 2026/12/31
source: @ottojung
kind: requirement

All existing Skrynia apps must use exclusively the shared grant-based interface implemented as one or a collection of ordinary WASM programs in Skrynia Tools. None of these apps requires custom server-side WASM. The recovered normative baseline is the grant authority and resource accounting specification at https://github.com/ottojung/Skrynia/blob/10cbf0d5ad00224e1375a4f2482965f8d3513559/docs/intent-location-authority.md and its API reference at https://github.com/ottojung/Skrynia/blob/10cbf0d5ad00224e1375a4f2482965f8d3513559/docs/api-spec.md . The generic kernel remains generic. Implement this interface before releasing the applications.

$id-0892437451510723
title: Minimal implementation of the specification
date: 2026/12/08
source: @ottojung
kind: constraint

Implement exactly the specified interface and nothing more. Do not add features, domain entities, operations, or separate services merely to make administration or migration convenient. Surface actual specification gaps or conflicts explicitly. The later [private-storage and explicit publication requirement](private-publication.md) adds scoped publication operations; it does not make ordinary object writes public.

$id-0874553764594837
title: Uniform grant authority for every client
date: 2026/12/08
source: @ottojung
kind: requirement

The CLI and web administration interface must use the same shared WASM programs and operations as every other client of the grant interface. Neither has any special WASM program of its own, privileged endpoint or separate application-interface authority. Administration uses the root token supplied by the operator. The interfaces reflect only specified entities such as grants, capabilities, scopes, quotas, usage and credentials, not users or accounts.

$id-9955907759373727
title: CLI bootstrap and web administration
date: 2026/12/08
source: @ottojung
kind: requirement

Develop a CLI to manage the grant interface and install the web administration interface. Use the web interface to install other applications and manage grants, capabilities and quotas. The web interface is an ordinary client of the common interface.

$id-4013692984671235
title: Concurrent database-backed grants over remote shared-RAM FFI
date: 2026/12/15
source: @ottojung
kind: requirement

The common grant service must support concurrent requests, using database
transactions rather than a global request lock and JSON metadata snapshot.
Use the generic Skrynia kernel and one separate trusted FFI provider
container. Ordinary WASM exchanges buffer data through the existing OS
shared-memory-backed open_ram object and invokes named typed HTTP FFI
functions with scalar offsets and lengths. Do not require an
application-specific kernel executable or persistent request mailbox.
Auxiliary native workers (including notification delivery and storage
reclamation) run in the provider container. Grant policy remains in WASM.

$id-7554935585865288
title: No migration or legacy code
date: 2026/12/31
source: @ottojung
kind: requirement

This is a clean break: Skrynia Tools, the grant service included, contains
no legacy compatibility and no migration code. Migration scripts are
acceptable only outside the repository.

$id-2343062284972995
title: Every grant service CI job's tests pass within one minute
date: 2026/12/31
source: @ottojung
kind: requirement

All of the grant service's tests must pass on CI in one minute or less. Each
CI job's test run, measured on CI itself, finishes within sixty seconds. A
suite that runs longer is cut down until it fits: deleting a lot of tests to
get there is acceptable, and is expected.
