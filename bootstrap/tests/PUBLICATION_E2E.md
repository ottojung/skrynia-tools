# Disposable compiled publication + Chromium bootstrap fixture

The Native components workflow's `bootstrap-real-e2e` job downloads the
compiled-stack and publication artifacts, verifies source revisions and
SHA-256 manifests, and runs this fixture against those exact binaries.

For a local replay, provide:

- `SKRYNIA_KIT`: directory containing `kernel-release`, `publication-root.wasm`
  and `provider`, with their expected SHA-256 hashes in
  `SKRYNIA_KIT_KERNEL_SHA256`, `SKRYNIA_KIT_PUBLICATION_ROOT_SHA256` and
  `SKRYNIA_KIT_PROVIDER_SHA256`.
- The four ordinary-stack artifact paths and expected hashes documented in
  the workflow (kernel, P0, ordinary P1 and echo guest). The test routes
  by public program ID directly to the generic kernel; no gateway credential.
- The exact ordinary manager artifact (`SKRYNIA_MANAGEMENT_WASM` and
  `SKRYNIA_MANAGEMENT_SHA256`) from the same verified compiled stack.
- `NGINX_BIN`, `CHROMIUM_BIN` and `SKRYNIA_PLAYWRIGHT_MODULE`: explicit paths
  to the local nginx executable, Chromium executable and Playwright module.

Then run `node bootstrap/tests/publication_bootstrap_e2e.mjs` from the
tools checkout. Missing inputs or mismatched artifact digests fail closed.
No default historical kit is used. The fixture does not rebuild, deploy,
modify production config, DNS, TLS or credentials. All roots and ports are
disposable and loopback-only.

The fixture boots the compiled reference provider and a kernel with the
compiled publication root WASM, runs the shipped `native-publish.mjs` through
the one-time installer, independently rehashes every served file, then drives
the published unlock page in real Chromium (wrong password, correct password,
scoped native session, reload re-lock). It also uses the published program
management page against the exact ordinary manager: denied credentials,
create, replace, verified execution, delete with a deliberately lost reply,
reload-preserved reconciliation guard and explicit reconciliation. Only
disposable fixtures and private temporary files are used.
