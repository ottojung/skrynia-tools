# Shared grant native wire, version 1

This is the transport binding of the pinned historical grant contract, not a
new domain model. Clients send the public 32-byte program ID followed by the
ordinary request frame to the existing opaque POST transport. Program 0 has
no knowledge of this protocol or credentials.

A request or response frame is:

    u32 little-endian JSON-header byte length | UTF-8 JSON header | raw bytes

The header is a JSON object. A request has `v:1` and `op`; a response has
`v:1`, `ok:true`, `result` (object or null), or `v:1`, `ok:false`,
`error` (stable error string). A definitive error carries no trailing data.
The complete response frame must be received before a client can treat the
operation as acknowledged. A transport failure or malformed response is an
unknown outcome for mutations. Concurrent requests use short metadata transactions and independently
reserved staging objects. A complete `busy` error frame is a definitive
rejection meaning the requested mutation did not commit (private staging
may have occurred), so a client may repeat the
identical request (the shared client does so with bounded exponential backoff; see
`grant-service/client/client.mjs`). It must not treat any other failure that
way.

The bearer `token` is the specified grant user token for object operations,
listing, inspection, delegation and subscription creation. For credential
issuance/revocation and grant subtree revocation it is the exact grant issuer
token. The subscription `capability` is its existing distinct credential.
No client identity, browser origin or program ID grants authority.
New subscriptions require a user token. Refresh of an identical endpoint,
scope and event set requires its existing subscription capability and rotates
that capability. Updating a subscription must include endpoint or keys (or both).

## Operations

All fields below are required unless marked ?. No payload bytes except the
raw object value on create/modify requests and successful get responses.

| op | header fields (in addition to v, op) | success result |
| --- | --- | --- |
| get | key | bytes, sha256; trailing object bytes |
| head | key | bytes, sha256 |
| create | token, key | bytes, sha256 |
| modify | token, key, ifSha256? | bytes, sha256 |
| delete | token, key, ifSha256? | null |
| publish | token, key, ifSha256 | null |
| unpublish | token, key | null |
| list | token, locations, limit? (default 1000), after? | keys, next? |
| delegate | token, locations, operations, maxBytes, maxObjects | id, issuerToken, locations, operations, maxBytes, maxObjects |
| inspect | token, id | id, parent, locations, operations, maxBytes, maxObjects, userCount, usage:{bytes,objects} |
| issueToken | token, id | grantId, userId, userToken |
| revokeToken | token, id, userId | null |
| revokeGrant | token, id | null |
| vapid | none | publicKey |
| subscribe | token?, capability?, locations, events?, endpoint, keys:{p256dh,auth} | id, capability, deduped |
| updateSubscription | id, capability, endpoint?, keys?:{p256dh,auth} | null |
| unsubscribe | id, capability | null |

The latest legacy normative contract at 10cbf0d5 defines hierarchical object keys, explicit grant authority fields, location matchers, limits, separate
operations, public known-key reads, byte CAS, credentials, subscription
behavior and error distinctions. HTTP-only cache/range/MIME behavior belongs
to the public static server, not an extra native grant operation. The generic
kernel retains its own health/version routes. No new admin/list-grants,
account or program-management opcode is implied.

## Explicit publication

All ABI storage, including `user/grant-service/versions`, is private to the
kernel and its authorized adapters. Operators must not mount or map it into
nginx. Ordinary storage operations do not create public web paths. The
existing known-key reads over this grant protocol are unchanged.

Both operations require the ordinary grant user token with the independent
`publish` permission and a scope covering the exact key. A `publish` pins
the selected version by comparing the supplied SHA-256 with stored metadata
inside the provider transaction; it does not re-read the object's bytes. An
`unpublish` may withdraw a public entry even after the private source was
removed, and does not delete the private object.

The grant guest invokes `sql_publication` through a generation-fenced shared
RAM slot. The trusted FFI provider serializes publication with the relevant
metadata transaction and hard-links the selected immutable version into the
separate public path. There are no persistent ticket files. The database
records each publication before its link is made, and the provider finishes
links that a crash left pending. A public version keeps its private file, even
after its object is replaced or deleted, until it is no longer public. Atomically
replacing a private object does not silently replace the public inode.
Source, provider-only staging and public output must be on the same
provider-visible filesystem mount; no byte copy or hash fallback. Only the
public output directory may be mounted read-only into nginx.

A definitive provider refusal is `publication_rejected`; a lost or malformed
acknowledgement is an unknown outcome. Do not automatically retry or replay
publication. Reconcile the actual public path first. A publish whose outcome
is unknown may still take effect shortly afterwards. A key cannot be public
while a key below it is public, or the reverse; such a publish is rejected.

## Persistence and background workers

SQLite stores grant authority, object metadata, staging reservations,
subscription state and delivery state. Immutable object bytes live in the
private version tree. The guest streams request bodies in 64 KiB chunks with
incremental hashing and the default object maximum is 10 GB. Native get verifies the
complete immutable object before emitting its success header, then
streams that same open file in 64 KiB chunks. A published inode is independent of later private replacements.

The trusted FFI provider runs the WebPush sender and storage reclaimer.
Delivery outcomes are committed through database transactions guarded by
subscription generation, so stale outcomes cannot erase a newer generation.
No receipt mailbox or persistent request transport is involved. The
provider and generic kernel communicate through typed scalar HTTP FFI and
OS-backed shared RAM; neither the database nor the FFI endpoint is public.

The service can keep copies on other hosts; see [replication](replication/README.md).
It is invisible to clients, except that a takeover after a failure can lose
the newest acknowledged changes.

See [database-host](database-host/README.md) for initialization, two-container
deployment and disposable qualification. Historical release evidence is
not a qualification of a later binary or image.
