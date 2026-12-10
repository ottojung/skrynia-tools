//! Reusable protocols for Skrynia.
#[cfg(not(target_arch = "wasm32"))]
pub mod grant;
pub mod p2;
pub mod sdk;
pub mod wire;
