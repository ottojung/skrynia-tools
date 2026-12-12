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

- Reads of known keys through the grant program require no token. That
  API is separate from static web hosting; a storage write never creates
  a static URL.
- Object mutations, listing, inspection and delegation require a
  **grant user token**. Publishing or unpublishing requires the separate
  `publish` operation on a grant covering the key.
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
repeating), 3 invalid input. `--timeout-secs N` sets the operator HTTP
deadline for the request; without it small operations default to 60
seconds and file-streaming transfers default to four hours. The value
must be positive. Select a suitable timeout for multi-gigabyte objects.
Object `create`, `modify`, `delete`, `get`,
`head`, `list`, `publish`, and `unpublish`, plus `delegate`, `inspect`, `issue-token`,
`revoke-token`, `revoke-grant`, `vapid`, `subscribe`,
`update-subscription` and `unsubscribe`, are the whole surface.

`create` and `modify` with `--file`, and every `get --out`, stream the
request or response file over HTTP in place instead of buffering it, so
object size is bounded by the service, not by client memory. The framing
is unchanged: 32-byte program ID, `u32` little-endian JSON-header
length, header, then body. A streamed upload hashes the exact bytes sent
and rejects the acknowledgement unless its byte count and SHA-256 match;
a streamed `get` writes to a temporary file, verifies the acknowledged
byte count and SHA-256, and only then renames it to `--out`. Any mismatch
is an unknown outcome, never a saved object. The static web admin still
buffers in the browser and is limited to what the browser can hold in
memory.

To make an exact stored version public, run `publish --key KEY --expect
SHA256` with the applicable grant user token. It sends the expected
digest and no file body. `unpublish --key KEY` removes the public name
without deleting the private object. An acknowledged publication
survives ordinary replacement or deletion of the private object until
an explicit publish or unpublish; reconcile unknown outcomes at the
static URL before manually retrying.

`install-web-admin --assets <web-admin-v3> --token <user-token>` (or
`--token-file`) installs the ordinary grant administration bundle as an
immutable release. Its content-derived release ID is the SHA-256 of the
same canonical file manifest used by the web release manager. The ten
shipped files (with `grant.html` named `index.html`) live at
`apps/admin/releases/<ID>/`. The separate program-management page is
excluded.

The CLI hashes all source files before mutation, claims the immutable
manifest first, streams create-only assets, explicitly publishes each
at its exact digest, and writes the private ready marker last. An
already sealed release is verified, not repaired or replaced. The CLI
installs or verifies, then publishes, `apps/admin/bootstrap.js` before
`apps/admin/index.html`. It changes `apps/admin/active.json` with an
ordinary digest CAS and publishes that pointer last. Repeating the exact
bundle changes no private objects, but confirms publication of the
stable files and pointer. Different bundles retain both versions;
rollback uses the same web release manager as any other application.

Stable bootstrap bytes are create-only for this CLI command; conflicting
stable files require explicit operator reconciliation, not an implicit
in-place upgrade. A failed or ambiguous acknowledgement stops without
replaying a write. Source files must remain stable during installation;
a changed file fails digest verification and cannot seal the release.

Root bootstrap uses the same userland API: `issue-token --id <root id>
--issuer <root issuer token>` mints the root user token. The local
startup hook that creates the root is coordinator-owned.

## Web administration

`grant.html` is an ordinary static page reusing `binary_transport.js`
and the shared `grant.js` request client. Its generic file installer writes a
selected local tree with ordinary `create`; an existing key is read
publicly, compared by SHA-256, and replaced with `modify` plus its byte
precondition. It never deletes, never retries an unknown outcome and has
no special backend. That direct installer uploads raw objects without
publishing them. Use an explicit publish operation for individual static
assets or the release section for an immutable bundle.

Release management (`release.js` + `release_ui.js`) uses only the same
operations. Release files live create-only under
`apps/NAME/releases/ID/` (ID is a full Git SHA or an operator-chosen safe
immutable identifier; `ready.json` is reserved and `index.html` is
required). Identical existing bytes are accepted, conflicting bytes are
refused, duplicate normalized paths are refused, and no write happens after
sealing unless explicit verification of the same contents is requested.
The private `ready.json` marker contains the exact file-set manifest
digest and is written only after all explicit publications acknowledge.
An unknown outcome stops installation. Markers with the
`skrynia-static-release-v2` schema certify publication; older markers do
not qualify. Reinstall an older release under a new ID to publish it
with this flow.

Activation verifies the ready marker and its matching manifest claim.
It then reads `apps/NAME/active.json`, writes `{release: ID}` with ordinary
`create` or digest-guarded `modify` if needed, and explicitly publishes
the exact pointer bytes. A retry after an unknown outcome must be a new
operator action. Activation and rollback do not scan the target release
or retained releases. This is a byte (digest) CAS, not a revision CAS: it rejects a stale write only while the
pointer bytes differ from the expected digest. It carries no monotonic
revision, so it cannot distinguish an A-B-A replay where the bytes return to
an earlier value. Retained ready
versions are listed with ordinary paginated `list` under
`apps/NAME/releases/*` (one application) or `apps/*` (all applications) and
verified against their ready markers; listing is
not grant enumeration. Install the stable bootstrap (`index.html`,
`bootstrap.js`) explicitly; it reads the public active pointer and redirects
once to the immutable release, preserving path, query and fragment. Nginx
routing of each app origin remains coordinator configuration.

Along additionally requires `sw.js`, `manifest.webmanifest` and `icon.svg`
at the stable app-origin root. Install those explicitly as stable root
assets with the ordinary direct installer, publish them explicitly by
digest, and keep them stable across releases. This is an installation requirement, not full PWA activation
proof.

The view displays no grant inventory because the specified interface
offers no grant enumeration: `inspect` needs the exact grant ID plus a
token of that same grant, so operators track IDs out of band. The page
flags this traversal gap instead of inventing a privileged listing
operation. The grant admin is installed and versioned by the CLI as
described above, and is visible in the same retained-release inventory.
