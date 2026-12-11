//! Deterministic network fakes and disposable fixtures. No real DNS.

#![allow(dead_code, unused_imports)]

mod fixtures;
mod net;
mod ssrf_cases;

pub use fixtures::{PRIV, vapid_key};
pub use net::{FakeResolver, FixedRng, one, resolver};
pub use ssrf_cases::{BAD_IPS, BAD_URLS};
