//! Authorization, lock, validation and cache failures.
use super::{ID, WASM, machine, program_path, request, verifier};
use skrynia_native_service::direct::fake;

fn status(request: &[u8]) -> [u8; 4] {
    crate::handle(&machine(), request)[..4].try_into().unwrap()
}

#[test]
fn wrong_secret_is_denied_without_any_mutation() {
    fake::seed(vec![], vec![verifier()]);
    let mut bad = request(0, WASM);
    bad[0] ^= 1;
    assert_eq!(status(&bad), (-100i32).to_le_bytes());
    assert!(fake::S.with(|s| s.borrow().files.iter().all(|(p, _)| !p.ends_with(".wasm"))));
}

#[test]
fn missing_verifier_is_denied() {
    fake::seed(vec![], vec![]);
    assert_eq!(status(&request(0, WASM)), (-100i32).to_le_bytes());
}

#[test]
fn busy_lease_reports_busy() {
    fake::seed(vec![], vec![verifier()]);
    fake::S.with(|s| {
        s.borrow_mut().ram.resize(81, 0);
        s.borrow_mut().ram[80] = 3;
    });
    assert_eq!(status(&request(0, WASM)), (-103i32).to_le_bytes());
}

#[test]
fn malformed_code_is_invalid() {
    fake::seed(vec![], vec![verifier()]);
    assert_eq!(status(&request(0, b"\0asm")), (-101i32).to_le_bytes());
}

#[test]
fn damaged_cache_index_prevents_managed_replace() {
    fake::seed(vec![], vec![verifier(), (program_path(&ID), WASM.to_vec())]);
    fake::S.with(|s| {
        let mut s = s.borrow_mut();
        s.ram
            .resize(skrynia_program_repository::cache::INITIAL_END as usize, 0);
        // The selected bucket must be valid before an existing program can change.
        s.ram[128 + usize::from(ID[0]) * 17] = 2;
    });
    let payload = [ID.as_slice(), b"\0asm\x01\0\0\0new"].concat();
    assert_eq!(status(&request(1, &payload)), (-104i32).to_le_bytes());
    fake::S.with(|s| assert_eq!(s.borrow().files[&program_path(&ID)], WASM));
}
