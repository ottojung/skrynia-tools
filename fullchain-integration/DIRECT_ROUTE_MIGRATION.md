# Direct program-ID native service route migration (starting point)

Base: `cc33c07` (PR146 head). Isolated branch `agent/captain-direct-program-id-kit-20261208`.
Owner domains: captain = this Rust fullchain harness; owner = web-admin/SDK/browser
fixtures; reserve = Along. No production or kernel change.

## Exact surface to migrate (counted at cc33c07)

- `fullchain-integration/src/bridge/{edge.rs,config.rs}`: sender bridge builds
  `webpush_sender::p1::Edge` (loopback edge endpoint, capability, origin).
- `EdgeProc` starts the kit `edge` member and is used across the scenario set
  (grep `EdgeProc` in fullchain-integration/src: many scenario modules,
  including negative push_one/p1_caps/edge_auth and wake/ctx).
- The exact kit roster (apps `scripts/current-stack-kit.mjs` ARTIFACTS) still
  names `edge`; a direct kit must change roster + manifest together with apps
  coordination, or keep `edge` as a historical member while the harness stops
  dialing it.

## Required order (not done here)

1. Define the direct native-service transport (replace `Edge` in the bridge)
   and a `DirectProc` that starts the native service without the gateway.
2. Port scenarios in dependency order: wake/ctx, positive chain, then negative
   edge_auth/p1_caps/push_one (keep security assertions exact; no silent skip).
3. Keep gateway-based tests present and labelled historical until the direct
   path covers the same security/exact-key push assertions.
4. Exact kit: assemble a direct-program-ID kit and verify with
   `tests/v3_proxy/verify_kit.py` on hosted CI; do not reuse stale artifact ids.

## Why no code change is included here

Disk is 8.8 GiB, below the 20 GiB hard floor for local builds, and the
migration spans many scenario files that must compile and pass exact security
tests. Landing it blind would risk breaking the coordinator's stack. This
branch records the exact starting point; it needs a build-capable host or
hosted CI iteration (and a PR) before code is trustworthy.
