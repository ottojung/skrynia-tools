# grant-delivery

Trusted local outbound WebPush sender for the shared grant service. It is a
host process, not a public wire operation and not part of the grant service
WASM guest.

The grant service remains the only writer of its authoritative
`state.json`. This sender:

- reads the nested `push` snapshot (`vapid`, `config`, `subscriptions`,
  `outbox`, `generation`) and the VAPID private key from that same state;
- selects due outbox entries and delivers a generic `changed` wake-up using
  the existing `webpush-sender` encryption, VAPID, endpoint and DNS-pinning
  primitives;
- appends immutable, generation- and record-identity-bound receipts
  (`ack`, `retry`, `retire`) to the service receipt directory;
- never mutates `state.json`. The guest folds receipts in its own durable
  transaction and removes consumed files.

Receipts are complete files written through a private temp file with
`fsync`, then `rename`, then a directory `fsync`. The sender holds an
exclusive lock in its receipt directory, so only one sender runs.

## Run

    grant_delivery <config.json>

Config fields: `push_state`, `receipt_dir`, `vapid_subject`, `ttl_secs`,
`topic` (32 hex chars), `max_attempts`, `batch`, `poll_ms` (`0` = one cycle).

No network is used by the test suite; real delivery is operator-configured.

## Example executable

`examples/compiled_snapshot.rs` runs the real sender over a guest-shaped
compiled snapshot with an injected fake transport (no sockets, no production
transport, no test mode):

    cargo run --example compiled_snapshot

It exercises one `ack`, one `retry` and one `retire` receipt and folds them
back through the same semantics as the guest consumer. To use an actual
guest-produced snapshot (for example from
`grant-service/guest/tests/real_guest.py`):

    cargo run --example compiled_snapshot -- \
        --state /path/state.json --receipts /path/receipts --status mixed

`--status` is `ack`, `retry`, `retire` or `mixed`. The example writes real
receipt files but never mutates the authoritative `state.json`.

For coordinator integration tests, `grant_delivery::testkit::run_once` accepts
caller-injected resolver/transport/clock/RNG and returns the sender report;
`grant_delivery::testkit::list_receipts` reads receipts with the strict
parser.

## External provider acceptance (opt-in, fixture only)

The existing external Web Push gate in the Apps repository creates a real
browser `PushManager` subscription, POSTs directly with Node crypto, and waits
for the browser service worker. The shared grant adaptation keeps its
fail-closed posture but moves the send to this sender and the subscription to
the shared guest:

- the shared guest registers the provider subscription in `state.json`;
- `external_acceptance` binds to that exact due record by SHA-256 of the
  endpoint, `p256dh` and `auth`;
- exactly one real HTTPS POST is made with the existing pinned-IP HTTPS transport;
- the ordinary receipt is written for the guest to fold; `state.json` is never
  written by the sender.

It is not the legacy native-P1/P2 external harness and does not use those
paths. No provider subscription is fabricated, and no production endpoint,
credential or data is used.

Opt-in is mandatory (`GRANT_EXTERNAL_PUSH_ACCEPTANCE=1`). The fixture contains
only hashes and policy:

```json
{
  "schema": "skrynia-grant-external-acceptance/v1",
  "endpointSha256": "<64 hex>",
  "p256dhSha256": "<64 hex>",
  "authSha256": "<64 hex>",
  "allowedHosts": ["updates.push.services.mozilla.com"],
  "vapidSubject": "mailto:ops@example.invalid",
  "ttlSecs": 60,
  "topic": "<32 hex>",
  "maxAttempts": 12
}
```

Run against a shared guest snapshot and its receipt directory (guest must be
quiescent for the duration):

    GRANT_EXTERNAL_PUSH_ACCEPTANCE=1 cargo run --example external_acceptance -- \
        --state /path/state.json --receipts /path/receipts \
        --fixture /path/fixture.json --evidence /path/evidence.json

Missing opt-in, fixture, due record, identity match, public DNS answer, VAPID
key or retry headroom fails closed before any send. A provider outcome other
than `ack` is reported and is not retried in the same run. No provider fixture
was available in this environment, so only the offline guards were exercised.
