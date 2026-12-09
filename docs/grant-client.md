# Shared grant client, CLI and web administration

The CLI (`grant-cli`), the static web administration view
(`web-admin-v3/grant.html` + `grant.js` + `grant_install.js`) and every
application use the exact same shared grant interface implemented as
ordinary WASM programs in Skrynia Apps. Neither the CLI nor the web view
has a special program, a privileged endpoint or an account model, and
neither adds operations beyond the shared grant wire contract maintained
alongside the Apps service (`grant-service/protocol.md` there, pinned
from the historical specification).

## Authority model

- Reads of known keys are public; no token is sent.
- Object mutations, listing, inspection and delegation require a
  **grant user token**.
- Credential issuance and revocation and grant subtree revocation
  require the exact **grant issuer token**. Issuer tokens cannot write
  objects; user tokens cannot mint credentials.
- The operator supplies the root token. The CLI accepts it via
  `--issuer-file` (preferred) or `--issuer`; the web view keeps it in a
  password field that is never persisted, logged or placed in a URL.
- The root issuer token cannot write objects. Use the same userland API
  as every grant: the root issuer mints a root user token with
  `issue-token`, then that user token performs ordinary operations.
  No client has authority the service does not grant.
- The local startup hook that creates the root and exposes it to the
  operator is owned by the coordinator; this client only consumes the
  supplied token. `init-local` writes non-secret config (endpoint and
  program ID), never a credential.

## CLI

`skrynia-grant-cli OP` performs exactly one shared operation per
invocation and never retries after an unknown outcome. Exit codes:
0 acknowledged, 1 definitive denial, 2 unknown outcome (reconcile before
repeating), 3 invalid input. Object `create`, `modify`, `delete`, `get`,
`head` and `list`, plus `delegate`, `inspect`, `issue-token`,
`revoke-token` and `revoke-grant`, are the whole surface.

## Web administration

`grant.html` is an ordinary static page reusing `binary_transport.js`
and the shared `grant.js` request client. Its file installer writes a
selected local tree with ordinary `create`; an existing key is read
publicly, compared by SHA-256, and replaced with `modify` plus its byte
precondition. It never deletes, never retries an unknown outcome and has
no special backend.

The view displays no grant inventory because the specified interface
offers no grant enumeration: `inspect` needs the exact grant ID plus a
token of that same grant, so operators track IDs out of band. The page
flags this traversal gap instead of inventing a privileged listing
operation. Static application hosting through ordinary grant operations
and full push subscriptions remain open integration questions.
