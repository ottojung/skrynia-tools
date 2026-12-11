#![cfg(feature = "test-transport")]

mod common;

#[test]
fn pinned_ip_tls_transport() {
    common::tls::proof();
}
