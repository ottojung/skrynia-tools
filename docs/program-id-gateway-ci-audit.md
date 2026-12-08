# Program-ID migration: gateway-based CI audit (2026-12-08)

Read-only audit at skrynia-tools main `1f77f13` (program-dispatch intent) and
kernel main `639d0e9`. No production change, no gate promotion.

## PR state (GitHub API, read-only)

| PR | Repo | Head | State |
|---|---|---|---|
| 144 | Skrynia (kernel) | `8023b16` descriptor error kinds | merged |
| 145 | Skrynia (kernel) | `c4f941e` kernel-only intents | merged |
| 146 | skrynia-tools | `ab21c59` management machine adapter | OPEN, base `coordinator/program-id-integrated-20261208` |

PR146 exact-head check-runs: 16 total, 9 success, 6 skipped
(`bootstrap-real-e2e`, `enospc-recovery`, `fullchain`, `trusted-edge-tests`,
`scale-1000`, `chromium-admin-e2e`), 1 failure: `compiled-stack`. Its
output text is empty in the anonymous API; logs are not accessible without a
credential, so the failure cause is not asserted here. PR146 is
coordinator-owned and was not modified.

## Remaining gateway-based CI jobs (`.github/workflows/native-components.yml`)

The fixed `v3-trusted-edge-gateway` is still built and exercised:

- `compiled-stack`: builds/tests the gateway (`cargo test --manifest-path
  v3-trusted-edge-gateway/Cargo.toml --locked --test compiled_service`,
  installs it as the kit `edge` member).
- `trusted-edge-tests`: `Swatinem/rust-cache` workspace
  `v3-trusted-edge-gateway -> target`; runs all gateway tests against the kit.
- `fullchain` / `chromium-admin-e2e`: consume the kit `edge` member and hash it
  (`sha256_gateway`).

## Disposition (decision)

The program-dispatch intent withdraws the fixed guest and the specialized
gateway. These jobs are therefore historical qualification of a retired
architecture, not current architecture intent. This audit does NOT delete
them: the currently accepted kit and downstream evidence still reference the
`edge` member, and removal must be coordinated with the replacement native
service acceptance so historical evidence is not confused with current
claims. Owners should (a) keep them labeled historical, (b) stop citing them
as current program-dispatch evidence, and (c) remove or re-scope them only in
a separate reviewed change after the new native-service acceptance path is
authoritative.

## Boundaries

No benchmark or performance work. No local heavy build (disk 8.5 GiB).
No change to coordinator branches or to production. ABI 3.1 preserved.
