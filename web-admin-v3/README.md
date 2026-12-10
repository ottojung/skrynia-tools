# Skrynia web administration (static front end)

**Transport:** public Program 0 invocation is the 32-byte routing ID followed
by the ordinary program payload. The program ID is a routing name, not a
credential. The client constructs that prefix; Program 0 does not interpret
application opcodes or capabilities.

## Installed grant bundle

`skrynia-grant-cli install-web-admin --assets web-admin-v3` publishes
the ordinary admin bundle at `apps/admin/releases/<content-manifest-SHA256>/`.
The ten immutable assets are:

| release-relative key | local asset |
| --- | --- |
| `index.html` | `grant.html` |
| `styles.css` | `styles.css` |
| `binary_transport.js` | `binary_transport.js` |
| `grant.js` | `grant.js` |
| `grant_install.js` | `grant_install.js` |
| `grant_admin.js` | `grant_admin.js` |
| `release.js` | `release.js` |
| `release_ui.js` | `release_ui.js` |
| `app_bootstrap.html` | `app_bootstrap.html` |
| `app_bootstrap.js` | `app_bootstrap.js` |

The CLI claims and seals this release using the same manifest format,
creates or verifies the two stable root bootstrap files, and activates
by ordinary digest CAS. It never modifies sealed release files. Retained
admin releases are visible and can be activated in the ordinary release
manager, including by the admin itself.

- `grant.html` + `grant_admin.js` are the ordinary static client for the
  shared grant interface. They expose the specified object and grant
  operations.
- `grant.js` is the shared request client: exact framing, operation headers,
  response decoding and input validation. The grant CLI uses the same
  operations from `src/grant`.
- `grant_install.js` is the generic raw object installer: ordinary `create`,
  or after a public `head` comparison `modify` plus its byte precondition. It
  never deletes and never replays a write after an unknown outcome. It is not
  described as an atomic release install.
- `release.js` + `release_ui.js` provide cooperative immutable releases:
  a create-only `manifest.json` file-set claim before any asset write,
  create-only asset files under `apps/NAME/releases/ID/`, `ready.json` sealing
  last with the exact file-set manifest digest, an `apps/NAME/active.json`
  digest CAS, and retained-version listing via ordinary paginated `list` for
  one application or all applications with the corresponding list authority.
  Activation is a constant number of operations. The active pointer CAS is a
  byte digest CAS, not a revision CAS; it makes no A-B-A replay claim.
- `app_bootstrap.html` + `app_bootstrap.js` are the stable entry installed at
  `apps/NAME/index.html` and `apps/NAME/bootstrap.js`. The bootstrap loads
  `/active.json` with no token and redirects once to the immutable release,
  preserving path, query and fragment; the HTML loads `/bootstrap.js` from
  the stable root so nested deep URLs resolve correctly. App-origin routing
  is coordinator configuration.
- `binary_transport.js` is the generic HTTP transport and public Program 0
  prefix. It adds no version byte, token or application metadata.

Stable PWA assets (`sw.js`, `manifest.webmanifest`, `icon.svg`) must be
explicitly installed at the stable app-origin root with the ordinary direct
installer; they are not synthesized by release installation.

There is no special administration backend, account model or privileged
runtime endpoint. Reads of known keys are public. Object mutations, listing,
inspection and delegation use a grant user token; credential issuance and
revocation use the exact grant issuer token. Tokens live only in password
fields for the session and are never persisted, logged or placed in a URL.
See [grant client](../docs/grant-client.md).

## Separate program management page

`program_management.html` + `program_management.js` + `program_management_ui.js`
operate the separate ordinary management program defined by the cooperative
[program repository protocol](../docs/program-repository-protocol.md). They
use a management credential entered per operation, not a grant token and not
Program 0 authentication. The page is not part of the grant bundle.

## Withdrawn native-service administration page

The former app-specific native-service admin page, its browser vault and its
native capability adapter are removed. Grant administration uses only the
ordinary shared grant operations above; it does not stage or activate native
service releases.

## Tests

Deterministic contract tests from the repository root:

```sh
node tests/web-admin-v3/management/binary_transport_bounds.mjs
node tests/web-admin-v3/management/p0_framing_decode.mjs
node tests/web-admin-v3/management/program_management.mjs
node tests/web-admin-v3/management/program_management_ui.mjs
node tests/web-admin-v3/management/release.mjs
```

`tests/web-admin-v3/management/grant.mjs` also needs the built
`skrynia-grant-cli` binary. Real-browser grant administration
(`tests/web-admin-v3/management/grant_real_chromium.mjs`) skips unless the
compiled kernel, Program 0, grant guest, bootstrap and CLI artifacts are
supplied. It serves the CLI-installed bytes and exercises admin self-rollback.
