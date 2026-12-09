# Pinned 1000-version / restart acceptance gate (real compiled stack)

`tests/web-admin-v3/p1_admin_scale_1000.mjs` is the real compiled ordinary
service release-history and restart test. It is not a simulator, production
operation or performance benchmark.

```text
shipped binary POST adapter -> generic kernel -> public-ID Program 0
    -> ordinary service (native registry opcodes)
```

Program 0 forwards the payload after the 32-byte routing ID and does not
authenticate or decode ordinary-service opcodes. The ordinary service
enforces its own independent capabilities.

## Run

Use the exact compiled stack produced by Native components CI. Verify the
source pins and every artifact using `tests/v3_proxy/verify_kit.py`. The
scale fixture consumes four of those verified artifacts. Supply the actual
paths and the corresponding independently verified SHA-256 digests:

```sh
SKRYNIA_KERNEL_OVERRIDE=/verified/kit/kernel \
SKRYNIA_KERNEL_SHA256_OVERRIDE=<kernel-sha256> \
SKRYNIA_P0_OVERRIDE=/verified/kit/root.wasm \
SKRYNIA_P0_SHA256_OVERRIDE=<dispatcher-sha256> \
SKRYNIA_P1_OVERRIDE=/verified/kit/service.wasm \
SKRYNIA_P1_SHA256_OVERRIDE=<service-sha256> \
SKRYNIA_ECHO_OVERRIDE=/verified/kit/echo.wasm \
SKRYNIA_ECHO_SHA256_OVERRIDE=<echo-sha256> \
E2E_EVIDENCE_OUT=/private/disposable/evidence.json \
node tests/web-admin-v3/p1_admin_scale_1000.mjs
```

No historical artifact default or gateway is accepted. All data and
credentials are disposable.

## Assertions

- 1000 distinct STAGE/SEAL pairs retain history without changing the active
  pointer. Bounded enumeration returns all ready versions without duplicate
  or missing hashes.
- Activation changes only the fixed 42-byte active record; every code blob
  and sealed-ready marker is preserved. The 76-byte ordinary-service
  activation frame has an additional 32-byte public routing prefix.
- Revision CAS prevents stale/ABA/future and unsealed activation; malformed
  frames, corrupt markers/blobs and unauthorized mutations fail closed.
- Public routing and ordinary-service read and write authority remain
  distinct. Unknown/truncated public IDs are rejected without routing to
  another program.
- Restart over the same private directories preserves committed state and
  uncommitted staging remains unactivatable.
- The shipped adapter reconciles lost acknowledgments using authoritative
  refresh, not automatic write replay.

The hosted test is disposable engineering evidence, not production
qualification, provider delivery, performance work or cutover approval.
Historical artifact hashes remain available in earlier Git revisions.
