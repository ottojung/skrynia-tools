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
