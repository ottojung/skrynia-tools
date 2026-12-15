# grant-delivery

One trusted outbound WebPush delivery for a grant-scoped subscription.
This library uses the `webpush-sender` encryption, VAPID signing,
endpoint validation and DNS-pinning primitives. It has no process,
filesystem or persistence responsibilities and adds no public operation.

The caller supplies a selected subscription and its generation, a
validated VAPID keypair, delivery policy and injected clock, randomness,
resolver and transport. `deliver` sends an encrypted generic `changed`
wake-up and returns Ack, Retry (attempt count and next deadline), or
Retire. HTTP 404/410 and definitive invalid endpoints retire; other
network, cryptographic and status failures retry. Provider Retry-After
is a floor on bounded exponential backoff.

The grant service owns durable outbox selection and conditional
acknowledgement in SQLite. Never hold a database transaction while
contacting an external endpoint. Newer generations must not be removed
by stale outcomes. The delivery library neither selects work nor writes
acknowledgements.

Qualification uses deterministic injected capabilities, without sockets:

    cargo test --locked --all-targets --manifest-path grant-delivery/Cargo.toml
    cargo clippy --locked --all-targets --manifest-path grant-delivery/Cargo.toml -- -D warnings
