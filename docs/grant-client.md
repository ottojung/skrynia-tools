# Shared grant client, CLI and web administration

The CLI (`grant-cli`), the static web administration view
(`web-admin-v3/grant.html` + `grant.js`) and every application use the
exact same shared grant interface implemented as ordinary WASM programs
in Skrynia Apps. Neither the CLI nor the web view has a special program,
a privileged endpoint or an account model, and neither adds operations
beyond the shared grant wire contract maintained alongside the Apps
service (`grant-service/protocol.md` there, pinned from the historical
specification).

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
- The root issuer token cannot write objects. Bootstrap the first
  operator user credential with `issue-token`, then use that user token
  for ordinary operations.

## CLI

`skrynia-grant-cli OP` performs exactly one shared operation per
invocation and never retries after an unknown outcome. Exit codes:
0 acknowledged, 1 definitive denial, 2 unknown outcome (reconcile before
repeating), 3 invalid input. `init-local --dir` writes only non-secret
local-host bootstrap config (`grant-admin.json` with endpoint and
program ID); it publishes nothing and stores no tokens. Static
application hosting through grant operations and push subscriptions
remain open integration questions; the CLI does not invent privileged
operations for them.

## Web administration

`grant.html` is an ordinary static page reusing `binary_transport.js`
and the shared `grant.js` request client. It displays no grant
inventory because the specified interface offers no grant enumeration:
`inspect` needs the exact grant ID plus a token of that same grant,
so operators track IDs out of band. The page flags this traversal gap
instead of inventing a privileged listing operation.
