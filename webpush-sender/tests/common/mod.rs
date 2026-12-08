//! Deterministic fakes and disposable fixtures. No real DNS or subscriber
//! traffic; the tls fake binds loopback only.
#![allow(dead_code, unused_imports)]
pub mod build;
pub mod claims;
pub mod fakes;
mod fixtures;
mod ledger_cases;
pub mod ledger_hard;
pub mod proc;
mod ssrf_cases;
#[cfg(feature = "test-transport")]
pub mod tls;

pub use build::build;
pub use build::res;
pub use claims::scan;
pub use claims::{jwt_aud, jwt_claims};
pub use fakes::{FakeP1, FakeResolver, FixedRng, ManualClock, ScriptedTransport, one, resolver};
pub use fixtures::{CAP, HINT, KEY, NS, PRIV, config, frame, sub_json, vapid_key};
pub use ssrf_cases::{BAD_IPS, BAD_URLS};

/// The two exact-key grammar copies (`config::validate` and `sub::scope`)
/// must agree with each other, and both must stop at P1's 255-byte bound.
pub fn exact_key_grammar_copies_agree() {
    let mut cfg = fixtures::config();
    for k in [
        b"a.b/c".as_slice(),
        b"*",
        b"/a",
        b"a//b",
        b".a",
        b"a\x7f",
        b"\xff",
    ] {
        cfg.key = k.to_vec();
        assert_eq!(
            cfg.validate().is_ok(),
            webpush_sender::sub::valid_exact_key(k),
            "{k:?}"
        );
    }
    cfg.key = vec![b'a'; webpush_sender::config::MAX_KEY + 1];
    assert_eq!(cfg.validate(), Err(webpush_sender::Error::Config("key")));
}
