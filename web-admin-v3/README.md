# Skrynia web administration (static front end)

**Transport:** public Program 0 invocation is the 32-byte routing ID followed
by the ordinary program payload. The program ID is a routing name, not a
credential. The client constructs that prefix; Program 0 does not interpret
application opcodes or capabilities.

## Installed grant bundle

`skrynia-grant-cli install-web-admin --assets web-admin-v3` publishes exactly
this bundle with ordinary grant `create`/`modify` operations:

| served key | local asset |
| --- | --- |
| `apps/admin/index.html` | `grant.html` |
| `apps/admin/styles.css` | `styles.css` |
| `apps/admin/binary_transport.js` | `binary_transport.js` |
| `apps/admin/grant.js` | `grant.js` |
| `apps/admin/grant_install.js` | `grant_install.js` |
| `apps/admin/grant_admin.js` | `grant_admin.js` |

- `grant.html` + `grant_admin.js` are the ordinary static client for the
  shared grant interface. They expose the specified object and grant
  operations and install a local file tree as static application files.
- `grant.js` is the shared request client: exact framing, operation headers,
  response decoding and input validation. The grant CLI uses the same
  operations from `src/grant`.
- `grant_install.js` writes every file with ordinary `create`, or after a
  public `head` comparison with `modify` plus its byte precondition. It never
  deletes and never replays a write after an unknown outcome.
- `binary_transport.js` is the generic HTTP transport and public Program 0
  prefix. It adds no version byte, token or application metadata.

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
```

`tests/web-admin-v3/management/grant.mjs` also needs the built
`skrynia-grant-cli` binary. Real-browser grant administration
(`tests/web-admin-v3/management/grant_real_chromium.mjs`) skips unless the
compiled kernel, Program 0 and external grant guest artifacts are supplied.
