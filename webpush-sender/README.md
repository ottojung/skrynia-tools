# WebPush delivery library

Generic WebPush cryptography and transport used by `grant-delivery`. This is a
library, not a standalone board client: it has no namespace service client,
hint pump, durable sender ledger, operator configuration file or command-line
process.

## Contract

- RFC 8291 `aes128gcm` payload encryption with injected `Rng`.
- ES256 VAPID JWT signing; the private key stays inside `VapidKey`.
- Strict `https://` endpoint validation: no userinfo or IP-literal host,
  global-unicast DNS answers only, one pinned address, no redirects.
- Pinned-IP HTTPS transport with webpki roots; DNS, clock and randomness are
  injected capabilities (`Resolver`, `Clock`, `Rng`).
- Errors distinguish configuration, wire, SSRF, crypto, transport and quota
  failures.
- Bounded payloads and response frames; no ambient network in tests.

`HttpsTransport::production()` is the ordinary transport.
`HttpsTransport::for_test()` exists only behind the non-default
`test-transport` feature for disposable loopback TLS fixtures; it must never
be enabled in a production build.

## Consumers

`grant-delivery/` is the active process. It owns grant snapshot parsing,
receipts, retry policy and operator configuration; it injects the OS clock,
randomness and DNS resolver into this library. See its README and binary.

## Tests

```sh
cargo test --manifest-path webpush-sender/Cargo.toml --locked --all-targets
cargo test --manifest-path webpush-sender/Cargo.toml --locked --all-targets --features test-transport
```

Synthetic endpoint, VAPID and encryption tests use disposable values only and
never contact an external push service.
