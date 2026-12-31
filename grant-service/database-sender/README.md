# SQLite outbox sender

Trusted local operator process, not a public grant operation. It reads a
bounded snapshot of due subscriptions, releases the read transaction, sends
an encrypted generic WebPush wakeup, then applies the receipt directly in
SQLite only if the pending generation and subscription identity still match.

The sender is a library worker of the single FFI provider, not a separate
container or standalone daemon. Configure its VAPID contact, topic,
TTL, batch, attempts and poll interval on the provider as documented in
[database-host](../database-host/README.md).
The sender uses the existing hardened WebPush transport and resolver checks.

No JSON snapshot or receipt directory is needed. A crash after sending but
before committing an acknowledgement may deliver a duplicate wakeup; it
cannot acknowledge a newer generation. Recipients must treat wakeups as
hints and re-read the authoritative application data.

Tests inject deterministic network capabilities and exercise successful
acknowledgement across database reopen, retry deadlines and exhaustion, and
a new object mutation occurring during network delivery.
